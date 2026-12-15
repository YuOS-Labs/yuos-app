"""Launch the installed Helium browser for the unified yuos-browser App."""

from __future__ import annotations

import os
import sys


def main() -> None:
    args = sys.argv[1:]
    if args and args[0] == "--gui":
        args = args[1:]
    os.execv("/usr/local/bin/yuos-open-browser", ["/usr/local/bin/yuos-open-browser", *args])


if __name__ == "__main__":
    main()
