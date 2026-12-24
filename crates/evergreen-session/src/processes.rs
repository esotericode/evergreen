// SPDX-License-Identifier: GPL-3.0-or-later
//! The launcher runs on one thread. Only it starts and reaps session processes.
use crate::locker::Locker;
use rustix::{
    io::Errno,
    process::{self, Pid, Signal, WaitOptions},
};
use std::{
    collections::HashSet,
    fs, io,
    os::unix::process::{CommandExt, ExitStatusExt},
    process::{ChildStdout, Command, ExitStatus, Stdio},
    time::Duration,
};
use tokio::{
    signal::unix::{self, SignalKind},
    time::{sleep, timeout},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Bus,
    River,
    Manager,
    Panel,
    Client,
    /// Asks for passwords. The desktop works without it.
    Agent,
}

pub struct Children {
    pub locker: Option<Locker>,
    changed: unix::Signal,
    running: Vec<(Pid, Role)>,
}

impl Children {
    pub fn new() -> io::Result<Self> {
        // Adopt descendants if a session component exits before its helpers.
        process::set_child_subreaper(Some(Pid::INIT))?;
        Ok(Self {
            locker: None,
            changed: unix::signal(SignalKind::child())?,
            running: Vec::new(),
        })
    }

    pub fn start(&mut self, role: Role, command: &mut Command) -> io::Result<Option<ChildStdout>> {
        self.start_with_input(role, command, Stdio::null())
    }

    pub fn start_with_input(
        &mut self,
        role: Role,
        command: &mut Command,
        input: Stdio,
    ) -> io::Result<Option<ChildStdout>> {
        // Terminal signals go to the supervisor. It owns the shutdown order.
        if role == Role::Manager {
            command.stdout(Stdio::piped());
        }
        let mut child = command
            .stdin(input)
            .process_group(0)
            .spawn()
            .map_err(|e| io::Error::new(e.kind(), format!("cannot start {role:?}: {e}")))?;
        let pid = Pid::from_child(&child);
        self.running.push((pid, role));
        evergreen_state::trace_line(format_args!("started {role:?} {}", pid.as_raw_pid()));
        // wait() below handles both direct children and adopted descendants.
        Ok(child.stdout.take())
    }

    pub async fn exited(&mut self) -> io::Result<(Role, ExitStatus)> {
        loop {
            while let Some((pid, status)) = process::wait(WaitOptions::NOHANG)? {
                let status = ExitStatus::from_raw(status.as_raw());
                if let Some(locker) = &mut self.locker
                    && locker.reaped(pid, status)
                {
                    continue;
                }
                if let Some(index) = self.running.iter().position(|&(id, _)| id == pid) {
                    let (_, role) = self.running.remove(index);
                    if role == Role::Agent {
                        eprintln!("no password prompts until the next login: {status}");
                        continue;
                    }
                    return Ok((role, status));
                }
            }
            if let Some(locker) = &mut self.locker {
                tokio::select! {
                    _ = self.changed.recv() => {}
                    result = locker.step() => result?,
                }
            } else {
                self.changed.recv().await;
            }
        }
    }

    pub async fn during<T>(
        &mut self,
        stage: &str,
        ready: impl Future<Output = io::Result<T>>,
    ) -> io::Result<T> {
        tokio::select! {
            biased;
            exit = self.exited() => {
                let (role, status) = exit?;
                Err(io::Error::other(format!("{role:?} exited during {stage}: {status}")))
            }
            result = timeout(Duration::from_secs(10), ready) => {
                result.map_err(|_| io::Error::new(io::ErrorKind::TimedOut, format!("timed out waiting for {stage}")))?
            }
        }
    }

    pub fn running(&self, role: Role) -> bool {
        self.running.iter().any(|&(_, child)| child == role)
    }

    // Losing River can also close the manager's pipe and several client
    // connections. Check the original children before announcing recovery.
    pub fn check_core(&mut self) -> io::Result<()> {
        for role in [Role::River, Role::Bus] {
            if let Some(index) = self.running.iter().position(|&(_, child)| child == role)
                && let Some((_, status)) =
                    process::waitpid(Some(self.running[index].0), WaitOptions::NOHANG)?
            {
                self.running.remove(index);
                let status = ExitStatus::from_raw(status.as_raw());
                return Err(io::Error::other(format!("{role:?} exited: {status}")));
            }
        }
        Ok(())
    }

    pub async fn stop_shell(&mut self) -> io::Result<()> {
        // The dead manager, its panel and the report pipe can signal loss
        // in any order. Reap both children before reusing their roles.
        for &(pid, role) in &self.running {
            if matches!(role, Role::Panel | Role::Manager) {
                send(pid, Signal::KILL)?;
            }
        }
        timeout(Duration::from_secs(2), async {
            while self.running(Role::Panel) || self.running(Role::Manager) {
                let (role, status) = self.exited().await?;
                if !matches!(role, Role::Panel | Role::Manager) {
                    return Err(io::Error::other(format!(
                        "{role:?} exited during recovery: {status}"
                    )));
                }
            }
            Ok(())
        })
        .await?
    }

    pub async fn shutdown(&mut self) -> io::Result<()> {
        // No wait between identifying and signalling a child, so its PID
        // cannot be reused. Stop clients before withdrawing their services.
        let mut notified = HashSet::new();
        if let Some(pid) = self.locker.as_ref().and_then(Locker::pid) {
            send(pid, Signal::TERM)?;
            notified.insert(pid);
        }
        for &(pid, _) in self.running.iter().rev() {
            send(pid, Signal::TERM)?;
            notified.insert(pid);
        }
        if let Ok(result) = timeout(Duration::from_secs(2), drain(Signal::TERM, notified)).await {
            return result;
        }
        eprintln!("forcing shutdown of remaining session children");
        timeout(Duration::from_secs(2), drain(Signal::KILL, HashSet::new()))
            .await
            .map_err(|_| io::Error::other("session children failed to stop"))?
    }
}

fn send(pid: Pid, signal: Signal) -> io::Result<()> {
    match process::kill_process(pid, signal) {
        Ok(()) | Err(Errno::SRCH) => Ok(()),
        Err(err) => Err(err.into()),
    }
}

// The private launcher is a Linux subreaper. Re-scan after reaping because
// grandchildren, even in a separate process group, may have become our children.
async fn drain(signal: Signal, mut notified: HashSet<Pid>) -> io::Result<()> {
    loop {
        match process::wait(WaitOptions::NOHANG) {
            Err(Errno::CHILD) => return Ok(()),
            Err(Errno::INTR) => continue,
            Ok(Some((pid, _))) => {
                notified.remove(&pid);
                continue;
            }
            Err(error) => return Err(error.into()),
            Ok(None) => {}
        }
        for id in fs::read_to_string("/proc/thread-self/children")?.split_whitespace() {
            let pid = id
                .parse()
                .ok()
                .and_then(Pid::from_raw)
                .ok_or_else(|| io::Error::other("invalid child PID"))?;
            if notified.insert(pid) {
                send(pid, signal)?;
            }
        }
        sleep(Duration::from_millis(25)).await;
    }
}
