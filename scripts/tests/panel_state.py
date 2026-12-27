# SPDX-License-Identifier: GPL-3.0-or-later
r"""The manager sends a snapshot on connect and whenever revisions skip.

Run with python3 -m doctest scripts/tests/panel_state.py.

>>> empty = "panel snapshot count=0 focus=0 revision=1 workspace=One\n"
>>> shown = "panel snapshot count=1 focus=1 revision=3 workspace=One\n"
>>> hidden = "panel update count=0 focus=0 revision=4 workspace=One\n"
>>> matches(empty + shown, count=1, focus=1)
True
>>> matches(empty + shown, count=0)
False
>>> matches(shown + hidden, focus=0)
True
>>> matches(hidden + shown.replace("revision=3", "revision=6"), count=0)
False
>>> matches(shown + "started Panel 28\n", count=1)
False
>>> matches(shown.rstrip(), count=1)
False
>>> matches("", count=0)
False
>>> matches(shown.replace("focus=1 ", "focus=10 "), focus=1)
False
>>> matches(shown, count=1, focus=1, workspace="Two")
False
"""
import re


def matches(log, *, count=None, focus=None, workspace=None):
    """Match the latest complete state of the current panel."""
    current = log.rsplit("started Panel ", 1)[-1]
    states = re.findall(r"panel (?:update|snapshot) count=(\d+) focus=(\d+) "
                        r"revision=\d+ workspace=(\w+)\n", current)
    if not states:
        return False
    windows, active, page = states[-1]
    return ((count is None or int(windows) == count)
            and (focus is None or int(active) == focus)
            and (workspace is None or page == workspace))
