"""Writes latest.json, the file the app's Check for updates button reads.

Usage: python tools/make_latest_json.py VERSION INSTALLER_URL SIG_FILE "notes" > latest.json
Upload latest.json, the installer and nothing else to the update address.
"""

import json
import sys
from datetime import datetime, timezone

version, url, sig_file, notes = sys.argv[1:5]
with open(sig_file, encoding="utf-8") as f:
    signature = f.read().strip()
json.dump(
    {
        "version": version,
        "notes": notes,
        "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": {"windows-x86_64": {"signature": signature, "url": url}},
    },
    sys.stdout,
    indent=2,
)
print()
