#!/usr/bin/env python3
"""Aggiunge al manifest generato da cargo-apk il receiver del promemoria giornaliero e
gli intent-filter per aprire il pacchetto contenuti con «Apri con Tremendous Preparator»
(cargo-apk non sa dichiararli). Uso: patch_manifest.py <in.xml> <out.xml>"""
import os
import re
import sys

RECEIVER = (
    '<receiver android:name="io.github.nernerone.tremendouspreparator.ReminderReceiver" android:exported="false">'
    '<intent-filter>'
    '<action android:name="android.intent.action.BOOT_COMPLETED"/>'
    '<action android:name="android.intent.action.MY_PACKAGE_REPLACED"/>'
    '</intent-filter></receiver>'
)

# pacchetto contenuti (.json.gz) da Download, browser o condivisione
MIMES = "".join(
    f'<data android:mimeType="{m}"/>'
    for m in ("application/gzip", "application/x-gzip", "application/octet-stream", "application/json")
)
# inviti ai gruppi di studio: link alla web app (si aprono anche nell'app, se l'utente lo sceglie)
INVITE_FILTER = (
    '<intent-filter><action android:name="android.intent.action.VIEW"/>'
    '<category android:name="android.intent.category.DEFAULT"/>'
    '<category android:name="android.intent.category.BROWSABLE"/>'
    '<data android:scheme="https" android:host="nernerone.github.io" android:pathPrefix="/tremendouspreparator"/>'
    "</intent-filter>"
)

PACK_FILTERS = (
    '<intent-filter><action android:name="android.intent.action.VIEW"/>'
    '<category android:name="android.intent.category.DEFAULT"/>'
    '<data android:scheme="content"/>' + MIMES + "</intent-filter>"
    '<intent-filter><action android:name="android.intent.action.SEND"/>'
    '<category android:name="android.intent.category.DEFAULT"/>' + MIMES + "</intent-filter>"
)

# Bluetooth tra telefoni vicini (Android 12+): non serve la posizione
BT_PERMS = (
    # fino ad Android 11: permessi Bluetooth classici e posizione per cercare i dispositivi
    '<uses-permission android:name="android.permission.BLUETOOTH" android:maxSdkVersion="30"/>'
    '<uses-permission android:name="android.permission.BLUETOOTH_ADMIN" android:maxSdkVersion="30"/>'
    '<uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" android:maxSdkVersion="30"/>'
    '<uses-permission android:name="android.permission.BLUETOOTH_CONNECT"/>'
    '<uses-permission android:name="android.permission.BLUETOOTH_ADVERTISE"/>'
    '<uses-permission android:name="android.permission.BLUETOOTH_SCAN" android:usesPermissionFlags="neverForLocation"/>'
)

# modalità concentrazione: servizio in primo piano che guarda l'app in primo piano (accesso
# all'utilizzo) e riporta all'app con un avviso sovrapposto (sovrapposizione ad altre app)
FOCUS_PERMS = (
    '<uses-permission android:name="android.permission.PACKAGE_USAGE_STATS"/>'
    '<uses-permission android:name="android.permission.SYSTEM_ALERT_WINDOW"/>'
    # concentrazione: «Non disturbare» durante il blocco (se scelto; accesso speciale dalle impostazioni)
    '<uses-permission android:name="android.permission.ACCESS_NOTIFICATION_POLICY"/>'
    '<uses-permission android:name="android.permission.FOREGROUND_SERVICE"/>'
    '<uses-permission android:name="android.permission.FOREGROUND_SERVICE_SPECIAL_USE"/>'
)
# app avviabili (per scegliere quelle permesse) e app del telefono (chiamate sempre possibili)
QUERIES = (
    "<queries>"
    '<intent><action android:name="android.intent.action.MAIN"/>'
    '<category android:name="android.intent.category.LAUNCHER"/></intent>'
    '<intent><action android:name="android.intent.action.DIAL"/></intent>'
    "</queries>"
)
FOCUS_SERVICE = (
    '<service android:name="io.github.nernerone.tremendouspreparator.FocusService" android:exported="false" android:process=":focus" '
    'android:foregroundServiceType="specialUse">'
    '<property android:name="android.app.PROPERTY_SPECIAL_USE_FGS_SUBTYPE" '
    'android:value="Blocco delle app non permesse durante una sessione di studio scelta dall\'utente"/>'
    "</service>"
)
TOLL_SERVICE = (
    '<service android:name="io.github.nernerone.tremendouspreparator.TollService" android:exported="false" android:process=":focus" '
    'android:foregroundServiceType="specialUse">'
    '<property android:name="android.app.PROPERTY_SPECIAL_USE_FGS_SUBTYPE" '
    'android:value="Attesa prima di aprire le app che distraggono, scelte dall\'utente"/>'
    "</service>"
)



def need(cond, msg):
    """Controllo che vale anche con `python3 -O` (gli assert lì spariscono)."""
    if not cond:
        sys.exit(f"patch_manifest: {msg}")


if len(sys.argv) != 3:
    sys.exit("uso: patch_manifest.py <in.xml> <out.xml>")
src, dst = sys.argv[1:3]
xml = open(src, encoding="utf-8").read()
for n in ('android:hasCode="true"', 'io.github.nernerone.tremendouspreparator.MainActivity', "POST_NOTIFICATIONS"):
    need(n in xml, f"manifest inatteso: manca {n}")
need(xml.count("<application") == 1 and xml.count("</application>") == 1, "serve una sola <application>")
if "android:allowBackup" in xml:
    xml = re.sub(r'android:allowBackup="[^"]*"', 'android:allowBackup="false"', xml, count=1)
else:
    xml = re.sub(r"<application\b", '<application android:allowBackup="false"', xml, count=1)
if "android:usesCleartextTraffic" in xml:
    xml = re.sub(r'android:usesCleartextTraffic="[^"]*"', 'android:usesCleartextTraffic="false"', xml, count=1)
else:
    xml = re.sub(r"<application\b", '<application android:usesCleartextTraffic="false"', xml, count=1)
if "BLUETOOTH_CONNECT" not in xml:
    xml = xml.replace("<application", BT_PERMS + "<application", 1)
# aggiornamenti dall'app: solo negli APK pubblicati su GitHub (la CI imposta TP_UPDATES=github;
# le build di F-Droid ne restano senza, e senza permesso)
INTERNAL_UPDATE_PERM = (
    '<permission android:name="io.github.nernerone.tremendouspreparator.permission.INTERNAL_UPDATE" '
    'android:protectionLevel="signature"/>'
    '<uses-permission android:name="io.github.nernerone.tremendouspreparator.permission.INTERNAL_UPDATE"/>'
)
if os.environ.get("TP_UPDATES") == "github":
    if "REQUEST_INSTALL_PACKAGES" not in xml:
        xml = xml.replace(
            "<application", '<uses-permission android:name="android.permission.REQUEST_INSTALL_PACKAGES"/><application', 1
        )
    if "INTERNAL_UPDATE" not in xml:
        xml = xml.replace("<application", INTERNAL_UPDATE_PERM + "<application", 1)
if "PACKAGE_USAGE_STATS" not in xml:
    xml = xml.replace("<application", FOCUS_PERMS + QUERIES + "<application", 1)
if "FocusService" not in xml:
    xml = xml.replace("</application>", FOCUS_SERVICE + "</application>", 1)
if "TollService" not in xml:
    xml = xml.replace("</application>", TOLL_SERVICE + "</application>", 1)
if "ReminderReceiver" not in xml:
    xml = xml.replace("</application>", RECEIVER + "</application>")
if "android.intent.action.SEND" not in xml:
    m = re.search(r'<activity\b[^>]*io\.github\.nernerone\.tremendouspreparator\.MainActivity[^>]*>', xml)
    need(m, "activity principale non trovata")
    tag = m.group(0)
    closed = tag.endswith("/>")
    # una sola istanza: un file aperto da un'altra app arriva a quella già aperta (onNewIntent)
    tag2 = tag[:-2].rstrip() if closed else tag[:-1]
    if "launchMode" not in tag:
        tag2 += ' android:launchMode="singleTask"'
    # un'attività senza figli (<activity …/>) diventa <activity …></activity> per accogliere i filtri
    tag2 += "></activity>" if closed else ">"
    xml = xml.replace(tag, tag2, 1)
    start = xml.index(tag2)
    end = xml.index("</activity>", start)
    xml = xml[:end] + PACK_FILTERS + INVITE_FILTER + xml[end:]
for n in (
    "<queries>",
    'android:allowBackup="false"',
    'android:usesCleartextTraffic="false"',
    'foregroundServiceType="specialUse"',
    "PROPERTY_SPECIAL_USE_FGS_SUBTYPE",
    "SYSTEM_ALERT_WINDOW",
):
    need(n in xml, f"manifest: manca {n}")
need(xml.index("<queries>") < xml.index("<application"), "<queries> va prima di <application>")
open(dst, "w", encoding="utf-8").write(xml)
print(xml)
