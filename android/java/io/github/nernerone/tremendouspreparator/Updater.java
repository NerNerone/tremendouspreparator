package io.github.nernerone.tremendouspreparator;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.content.pm.SigningInfo;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.security.MessageDigest;
import java.util.HashSet;
import java.util.Set;
import java.util.UUID;

/**
 * Aggiornamento dell'app (solo APK distribuiti su GitHub): verifica pacchetto, firma, versione e
 * canale prima di passare l'APK all'installatore di sistema.
 */
final class Updater {
    private static final String ACTION = "io.github.nernerone.tremendouspreparator.AGGIORNAMENTO";
    private static final String PERM = "io.github.nernerone.tremendouspreparator.permission.INTERNAL_UPDATE";
    private static final String EXTRA_TOKEN = "io.github.nernerone.tremendouspreparator.TOKEN";
    private static final long MAX_APK_BYTES = 200_000_000L;
    private static boolean registered = false;
    private static volatile String activeToken = null;

    private Updater() {}

    /** Avvia l'installazione; restituisce "" se è partita, altrimenti il motivo. */
    static String install(Activity a, String path) {
        try {
            if (Build.VERSION.SDK_INT >= 26 && !a.getPackageManager().canRequestPackageInstalls()) {
                // permesso «Installa app sconosciute» per questa app: si concede una volta
                Intent s = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:" + a.getPackageName()));
                a.startActivity(s);
                return "concedi «Installa app sconosciute» a questa app, poi premi di nuovo Aggiorna";
            }
            File f = new File(path);
            if (!f.isFile() || f.length() <= 0 || f.length() > MAX_APK_BYTES) {
                return "file APK non valido";
            }
            PackageManager pm = a.getPackageManager();
            String checkErr = verifyArchive(pm, a.getPackageName(), f.getAbsolutePath());
            if (checkErr != null) {
                return checkErr;
            }
            PackageInstaller pi = pm.getPackageInstaller();
            PackageInstaller.SessionParams params =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            params.setAppPackageName(a.getPackageName());
            params.setSize(f.length());
            int id = pi.createSession(params);
            try (PackageInstaller.Session session = pi.openSession(id)) {
                try (InputStream in = new FileInputStream(f);
                     OutputStream out = session.openWrite("app.apk", 0, f.length())) {
                    byte[] buf = new byte[1 << 16];
                    int n;
                    while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                    session.fsync(out);
                }
                String token = UUID.randomUUID().toString();
                activeToken = token;
                listen(a.getApplicationContext());
                Intent result = new Intent(ACTION).setPackage(a.getPackageName()).putExtra(EXTRA_TOKEN, token);
                int flags = PendingIntent.FLAG_UPDATE_CURRENT
                    | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
                PendingIntent pending = PendingIntent.getBroadcast(a, id, result, flags);
                session.commit(pending.getIntentSender());
            }
            return "";
        } catch (Exception e) {
            return e.toString();
        }
    }

    /** Verifica packageName, certificato di firma, monotonicità di versionCode e canale prima dell'installazione. */
    @SuppressWarnings("deprecation")
    private static String verifyArchive(PackageManager pm, String expectedPkg, String apkPath) throws Exception {
        int flags = Build.VERSION.SDK_INT >= 28
            ? PackageManager.GET_SIGNING_CERTIFICATES
            : PackageManager.GET_SIGNATURES;
        PackageInfo installed = pm.getPackageInfo(expectedPkg, flags);
        PackageInfo archive = pm.getPackageArchiveInfo(apkPath, flags);
        if (archive == null) {
            return "APK non leggibile o corrotto";
        }
        if (!expectedPkg.equals(archive.packageName)) {
            return "pacchetto APK non corrispondente a questa app";
        }
        Set<String> instSigners = signerDigests(installed);
        Set<String> archSigners = signerDigests(archive);
        if (instSigners.isEmpty() || !instSigners.equals(archSigners)) {
            return "certificato di firma dell'APK non corrispondente a questa app";
        }
        long instCode = versionCode(installed);
        long archCode = versionCode(archive);
        if (archCode < instCode) {
            return "aggiornamento rifiutato: versione inferiore a quella installata";
        }
        String instName = installed.versionName != null ? installed.versionName : "";
        String archName = archive.versionName != null ? archive.versionName : "";
        boolean instBeta = instName.contains("+");
        boolean archBeta = archName.contains("+");
        if (!instBeta && archBeta) {
            return "aggiornamento rifiutato: impossibile sostituire una release stabile con una beta";
        }
        if (!instBeta && archCode == instCode) {
            return "aggiornamento rifiutato: versione non più recente di quella installata";
        }
        if (instBeta && archCode == instCode) {
            long instBuild = parseBuildNumber(instName);
            long archBuild = parseBuildNumber(archName);
            if (instBuild >= 0 && archBuild >= 0 && archBuild <= instBuild) {
                return "aggiornamento rifiutato: build beta non più recente di quella installata";
            }
        }
        return null;
    }

    @SuppressWarnings("deprecation")
    private static long versionCode(PackageInfo pi) {
        return Build.VERSION.SDK_INT >= 28 ? pi.getLongVersionCode() : pi.versionCode;
    }

    private static long parseBuildNumber(String versionName) {
        int plus = versionName.indexOf('+');
        if (plus < 0) return -1L;
        String tail = versionName.substring(plus + 1);
        int dash = tail.indexOf('-');
        String num = (dash >= 0 ? tail.substring(0, dash) : tail).trim();
        try {
            return Long.parseLong(num);
        } catch (NumberFormatException e) {
            return -1L;
        }
    }

    @SuppressWarnings("deprecation")
    private static Set<String> signerDigests(PackageInfo pi) throws Exception {
        Set<String> out = new HashSet<>();
        Signature[] sigs = null;
        if (Build.VERSION.SDK_INT >= 28) {
            SigningInfo si = pi.signingInfo;
            if (si != null) {
                sigs = si.getApkContentsSigners();
            }
        } else {
            sigs = pi.signatures;
        }
        if (sigs == null) return out;
        MessageDigest md = MessageDigest.getInstance("SHA-256");
        for (Signature s : sigs) {
            if (s == null) continue;
            byte[] d = md.digest(s.toByteArray());
            StringBuilder sb = new StringBuilder(d.length * 2);
            for (byte b : d) {
                sb.append(Character.forDigit((b >>> 4) & 0xF, 16));
                sb.append(Character.forDigit(b & 0xF, 16));
            }
            out.add(sb.toString());
        }
        return out;
    }

    /** La schermata di conferma allegata all'esito (API tipizzata da Android 13). */
    @SuppressWarnings("deprecation")
    private static Intent confirmIntent(Intent i) {
        if (Build.VERSION.SDK_INT >= 33) {
            return i.getParcelableExtra(Intent.EXTRA_INTENT, Intent.class);
        }
        return i.getParcelableExtra(Intent.EXTRA_INTENT);
    }

    /** Esito della sessione: se serve la conferma dell'utente si apre la schermata di sistema. */
    private static synchronized void listen(Context c) {
        if (registered) return;
        registered = true;
        BroadcastReceiver r = new BroadcastReceiver() {
            @Override
            public void onReceive(Context ctx, Intent i) {
                String tok = i.getStringExtra(EXTRA_TOKEN);
                if (activeToken == null || !activeToken.equals(tok)) return;
                int status = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
                if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                    Intent confirm = confirmIntent(i);
                    if (confirm != null
                            && (confirm.getComponent() == null
                                || !ctx.getPackageName().equals(confirm.getComponent().getPackageName()))) {
                        confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                        ctx.startActivity(confirm);
                    }
                } else {
                    activeToken = null;
                }
            }
        };
        IntentFilter f = new IntentFilter(ACTION);
        if (Build.VERSION.SDK_INT >= 33) {
            c.registerReceiver(r, f, Context.RECEIVER_NOT_EXPORTED);
        } else {
            c.registerReceiver(r, f, PERM, null);
        }
    }
}
