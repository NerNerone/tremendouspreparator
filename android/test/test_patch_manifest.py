#!/usr/bin/env python3
"""Prove di patch_manifest.py: uso python3 -I android/test/test_patch_manifest.py (dalla radice)."""
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "..", "patch_manifest.py")
SAMPLE = open(os.path.join(HERE, "manifest_sample.xml"), encoding="utf-8").read()


def run(xml, *flags, env=None):
    with tempfile.TemporaryDirectory() as d:
        src, dst = os.path.join(d, "in.xml"), os.path.join(d, "out.xml")
        open(src, "w", encoding="utf-8").write(xml)
        p = subprocess.run([sys.executable, *flags, SCRIPT, src, dst], capture_output=True, text=True,
                           env={**os.environ, **(env or {})})
        out = open(dst, encoding="utf-8").read() if p.returncode == 0 else None
        return p.returncode, out, p.stderr


def check(cond, msg):
    if not cond:
        sys.exit(f"FALLITO: {msg}")


# manifest come lo genera cargo-apk
code, out, err = run(SAMPLE)
check(code == 0, f"manifest normale: {err}")
for n in ("ReminderReceiver", "FocusService", 'android:launchMode="singleTask"', "android.intent.action.SEND",
          'android:allowBackup="false"', 'android:usesCleartextTraffic="false"', "BLUETOOTH_CONNECT",
          "POST_PROMOTED_NOTIFICATIONS"):
    check(n in out, f"manca {n}")
check("REQUEST_INSTALL_PACKAGES" not in out, "senza TP_UPDATES niente permesso di installare (F-Droid)")
check(out.count("<activity") == out.count("</activity>"), "attività chiuse")

# idempotente: una seconda passata non aggiunge nulla
code2, out2, _ = run(out)
check(code2 == 0 and out2 == out, "seconda passata diversa")

# APK di GitHub: permessi degli aggiornamenti
code, gh, _ = run(SAMPLE, env={"TP_UPDATES": "github"})
check(code == 0 and "REQUEST_INSTALL_PACKAGES" in gh and "INTERNAL_UPDATE" in gh, "permessi aggiornamenti")

# attività senza figli (<activity …/>): diventa aperta e accoglie i filtri
closed = SAMPLE.replace(
    '<activity android:name="io.github.nernerone.tremendouspreparator.MainActivity" android:exported="true" android:configChanges="orientation|screenSize">\n'
    '<meta-data android:name="android.app.lib_name" android:value="tremendouspreparator"/>\n'
    '<intent-filter><action android:name="android.intent.action.MAIN"/><category android:name="android.intent.category.LAUNCHER"/></intent-filter>\n'
    "</activity>",
    '<activity android:name="io.github.nernerone.tremendouspreparator.MainActivity" android:exported="true"/>',
)
check(closed != SAMPLE, "esempio auto-chiuso non costruito")
code, out, err = run(closed)
check(code == 0, f"attività auto-chiusa: {err}")
check(out.count("<activity") == out.count("</activity>") == 1 and "android.intent.action.SEND" in out, "filtri nell'attività")

# manifest inatteso: errore, anche con -O (gli assert spariscono)
for flags in ((), ("-O",)):
    code, _, err = run(SAMPLE.replace("MainActivity", "AltraActivity"), *flags)
    check(code != 0 and "MainActivity" in err, f"manifest senza MainActivity accettato {flags}")
    code, _, _ = run(SAMPLE.replace("</application>", "</application><application></application>"), *flags)
    check(code != 0, f"due <application> accettate {flags}")

print("patch_manifest: tutte le prove passate")
