package app.rmbrowser;

import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.content.pm.SigningInfo;
import android.app.PendingIntent;
import android.net.ConnectivityManager;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;

import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;

/** The parts of updating that need Android itself. They cannot be run on a computer, so they are kept small. */
final class Installer {
    private Installer() {
    }

    /** "owner/repo" from the manifest (put there by the build), or empty for a build made by hand. */
    static String repo(Context c) {
        try {
            PackageManager pm = c.getPackageManager();
            Bundle b = pm.getApplicationInfo(c.getPackageName(), PackageManager.GET_META_DATA).metaData;
            String v = b == null ? null : b.getString("app.rmbrowser.UPDATE_REPO");
            return v == null ? "" : v.trim();
        } catch (PackageManager.NameNotFoundException | RuntimeException e) {
            return "";
        }
    }

    /** True on mobile data, where a download may cost money. When in doubt, say yes. */
    static boolean metered(Context c) {
        try {
            ConnectivityManager cm = (ConnectivityManager) c.getSystemService(Context.CONNECTIVITY_SERVICE);
            return cm == null || cm.isActiveNetworkMetered();
        } catch (RuntimeException e) {
            return true;
        }
    }

    static boolean canInstall(Context c) {
        return c.getPackageManager().canRequestPackageInstalls();
    }

    /** Opens the screen where the person allows this app to install apps. */
    static void askPermission(Context c) {
        try {
            Intent i = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + c.getPackageName()));
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            c.startActivity(i);
        } catch (RuntimeException e) {
            // no such screen on this phone: the toast already says what to do
        }
    }

    /**
     * Null when the downloaded file is a newer build of this app signed with the same key. Otherwise a sentence that
     * says why Android would refuse it. A build signed with another key (for example the throw-away test key that
     * GitHub builds use when no signing key is set up) cannot be installed over this one.
     */
    static String problem(Context c, File apk) {
        try {
            PackageManager pm = c.getPackageManager();
            PackageInfo mine = pm.getPackageInfo(c.getPackageName(), PackageManager.GET_SIGNING_CERTIFICATES);
            PackageInfo got = pm.getPackageArchiveInfo(apk.getPath(), PackageManager.GET_SIGNING_CERTIFICATES);
            if (got == null) return "The downloaded file could not be read as an app.";
            if (!c.getPackageName().equals(got.packageName)) return "The downloaded file is not RM Browser.";
            if (got.getLongVersionCode() <= mine.getLongVersionCode()) return "The downloaded file is not newer than this app.";
            List<byte[]> installed = signers(mine.signingInfo, false);
            List<byte[]> offered = signers(got.signingInfo, false);
            // If this phone cannot tell us who signed a file, let Android decide: it says no itself when the keys differ.
            if (installed.isEmpty() || offered.isEmpty()) return null;
            if (AppUpdate.sameSigners(installed, offered)) return null;
            // A key that was changed on purpose lists the old key in its history.
            List<byte[]> history = signers(got.signingInfo, true);
            for (byte[] old : installed) {
                boolean hit = false;
                for (byte[] h : history) {
                    if (java.util.Arrays.equals(old, h)) hit = true;
                }
                if (!hit) {
                    return "The new version is signed with a different key than this app, so Android would refuse to install "
                            + "it over this one. Make your own signing key once (see the README) so updates install; until "
                            + "then, remove this app and install the new file by hand. Removing the app deletes its data, "
                            + "so back up to OneDrive first.";
                }
            }
            return null;
        } catch (PackageManager.NameNotFoundException | RuntimeException e) {
            return "The downloaded file could not be checked.";
        }
    }

    private static List<byte[]> signers(SigningInfo s, boolean history) {
        List<byte[]> out = new ArrayList<>();
        if (s == null) return out;
        Signature[] sigs = history ? s.getSigningCertificateHistory() : s.getApkContentsSigners();
        if (sigs != null) {
            for (Signature g : sigs) out.add(g.toByteArray());
        }
        return out;
    }

    /**
     * Gives the file to Android's installer in a session, so the installer never has to open a file of ours (that is
     * what fails with "open failed: EACCES" when an APK is opened from inside another app). Android answers through
     * {@link UpdateResult}.
     */
    static void install(Context c, File apk) throws IOException {
        PackageInstaller pi = c.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(c.getPackageName());
        params.setSize(apk.length());
        int id = pi.createSession(params);
        try (PackageInstaller.Session s = pi.openSession(id)) {
            try (InputStream in = new FileInputStream(apk); OutputStream out = s.openWrite("rm-browser.apk", 0, apk.length())) {
                byte[] buf = new byte[64 * 1024];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                s.fsync(out);
            }
            Intent back = new Intent(c, UpdateResult.class);
            PendingIntent pending = PendingIntent.getBroadcast(c, id, back, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_MUTABLE);
            s.commit(pending.getIntentSender());
        } catch (IOException | RuntimeException e) {
            try {
                pi.abandonSession(id);
            } catch (RuntimeException ignored) {
                // already gone
            }
            throw e;
        }
    }
}
