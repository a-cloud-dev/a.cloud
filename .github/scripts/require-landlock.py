import ctypes
import platform
import sys

LANDLOCK_CREATE_RULESET = 444
ASK_FOR_VERSION = 1

version = ctypes.CDLL(None, use_errno=True).syscall(LANDLOCK_CREATE_RULESET, None, 0, ASK_FOR_VERSION)
print(f"kernel {platform.release()}, Landlock {version}")
if version < 1:
    sys.exit(
        "::error::This runner has no Landlock, so the sandbox cannot be tested here. "
        "Set the repository variable SANDBOX_RUNNER to ubuntu-24.04 and start again."
    )
