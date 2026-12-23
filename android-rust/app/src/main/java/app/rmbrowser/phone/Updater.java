package app.rmbrowser.phone;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.content.pm.SigningInfo;
import android.net.ConnectivityManager;
import android.os.Build;

import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Arrays;
import java.util.function.BooleanSupplier;

/**
 * The parts of updating that need Android itself; the Rust program does the checking and downloading (logic/update.rs).
 * These calls cannot be run on a computer, so they are kept small.
 */
final class Updater {
    private static final String CHANNEL = "updates";
    private static final int NOTIFICATION = 1;

    /** Set when Android wanted to ask after all: not tried again until the app is started anew. */
    static volatile boolean quietRefused;

    private Updater() {
    }

    /**
     * True when an update may go in without a question: Android 12 or later, this app already allowed to install apps,
     * and no refusal so far. Android still has the last word (some phones always ask).
     */
    static boolean canBeQuiet(Context c) {
        try {
            return Build.VERSION.SDK_INT >= 31 && !quietRefused && c.getPackageManager().canRequestPackageInstalls();
        } catch (RuntimeException e) {
            return false;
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

    /**
     * Null when the downloaded file is a newer build of this app that Android should accept. Otherwise a sentence that
     * says why it would refuse it, for example a file signed with another key.
     */
    static String problem(Context c, File apk) {
        try {
            PackageManager pm = c.getPackageManager();
            PackageInfo mine = pm.getPackageInfo(c.getPackageName(), PackageManager.GET_SIGNING_CERTIFICATES);
            PackageInfo got = pm.getPackageArchiveInfo(apk.getPath(), PackageManager.GET_SIGNING_CERTIFICATES);
            if (got == null) return "The downloaded file could not be read as an app.";
            if (!c.getPackageName().equals(got.packageName)) return "The downloaded file is not RM Browser.";
            if (got.getLongVersionCode() <= mine.getLongVersionCode()) return "The downloaded file is not newer than this app.";
            Signature[] installed = signers(mine.signingInfo, false);
            // a key that was changed on purpose lists the old one in its history
            Signature[] offered = signers(got.signingInfo, false);
            Signature[] history = signers(got.signingInfo, true);
            // when this phone cannot tell who signed a file, Android decides: it says no itself when the keys differ
            if (installed.length == 0 || offered.length == 0) return null;
            for (Signature old : installed) {
                if (!Arrays.asList(offered).contains(old) && !Arrays.asList(history).contains(old)) {
                    return "The new version is signed with a different key than this app, so Android would refuse to "
                            + "install it over this one. Make your own signing key once (see the README) so updates "
                            + "install; until then, remove this app and install the new file by hand. Removing the app "
                            + "deletes its data, so back up to OneDrive first.";
                }
            }
            return null;
        } catch (PackageManager.NameNotFoundException | RuntimeException e) {
            return "The downloaded file could not be checked.";
        }
    }

    private static Signature[] signers(SigningInfo s, boolean history) {
        if (s == null) return new Signature[0];
        Signature[] out = history ? s.getSigningCertificateHistory() : s.getApkContentsSigners();
        return out != null ? out : new Signature[0];
    }

    /**
     * Gives the file to Android's installer in a session, so the installer never has to open a file of ours. Android
     * answers through {@link UpdateResult}. From Android 12 an app may update itself without a question; where that is
     * not allowed Android asks the person first. A quiet install never asks, and is dropped when {@code cameBack} says
     * the person is using the app again.
     */
    static void install(Context c, File apk, boolean quiet, BooleanSupplier cameBack) throws IOException {
        PackageInstaller pi = c.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(c.getPackageName());
        params.setSize(apk.length());
        if (Build.VERSION.SDK_INT >= 31) {
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
        }
        int id = pi.createSession(params);
        try (PackageInstaller.Session s = pi.openSession(id)) {
            try (InputStream in = new FileInputStream(apk); OutputStream out = s.openWrite("rm-browser.apk", 0, apk.length())) {
                byte[] buf = new byte[64 * 1024];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                s.fsync(out);
            }
            if (quiet && cameBack.getAsBoolean()) {
                pi.abandonSession(id);
                return;
            }
            // Android adds its answer to this message, so it has to be changeable; it can only reach our own receiver
            PendingIntent back = PendingIntent.getBroadcast(c, id,
                    new Intent(c, UpdateResult.class).putExtra("quiet", quiet),
                    PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_MUTABLE);
            s.commit(back.getIntentSender());
        } catch (IOException | RuntimeException e) {
            try {
                pi.abandonSession(id);
            } catch (RuntimeException ignored) {
                // already gone
            }
            throw e;
        }
    }

    /** "Update ready", for a download that finished while the app was not on screen. */
    static void notifyReady(Context c, String version) {
        try {
            NotificationManager nm = (NotificationManager) c.getSystemService(Context.NOTIFICATION_SERVICE);
            Intent app = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
            if (nm == null || app == null || !nm.areNotificationsEnabled()) return;
            NotificationChannel channel = new NotificationChannel(CHANNEL, "App updates", NotificationManager.IMPORTANCE_LOW);
            channel.setDescription("Tells you when a new version of RM Browser is ready to install.");
            nm.createNotificationChannel(channel);
            nm.notify(NOTIFICATION, new Notification.Builder(c, CHANNEL)
                    .setSmallIcon(R.drawable.ic_system_update)
                    .setContentTitle("Update ready")
                    .setContentText("RM Browser " + version + " is ready. Open Settings, About RM Browser to install it.")
                    .setContentIntent(PendingIntent.getActivity(c, 0, app,
                            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT))
                    .setAutoCancel(true)
                    .build());
        } catch (RuntimeException e) {
            // no notification is not a reason to stop
        }
    }

    /** Takes "Update ready" away: the person is in the app. */
    static void clearNotification(Context c) {
        try {
            NotificationManager nm = (NotificationManager) c.getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm != null) nm.cancel(NOTIFICATION);
        } catch (RuntimeException e) {
            // nothing to take away
        }
    }
}
