package app.rmbrowser;

import android.Manifest;
import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;

/**
 * RM Browser's own notifications. There is one kind: "Update ready", sent when a new version has finished downloading while the
 * app is not on screen. (Downloads of files have their own notification, made by Android's download manager.)
 *
 * Since Android 13 the switch "may this app show notifications" is a permission the app must ask for. An app that never asks
 * shows Android's notification page with everything off and greyed out, which is why the Settings row asks first.
 */
final class Notifier {
    static final String CHANNEL_UPDATES = "updates";
    static final int ID_UPDATE = 1;
    static final int REQUEST_CODE = 73;

    private Notifier() {}

    /** Android 13 (API 33) and later need the permission; earlier versions have no question. */
    static boolean needsPermission(int sdk, boolean granted) {
        return sdk >= 33 && !granted;
    }

    /** The second line of the notification. */
    static String updateText(String version) {
        String v = version == null ? "" : version.trim();
        String what = v.isEmpty() ? "A new version of RM Browser is ready." : "RM Browser " + v + " is ready.";
        return what + " Open Settings, About RM Browser to install it.";
    }

    private static NotificationManager manager(Context ctx) {
        Object o = ctx.getSystemService(Context.NOTIFICATION_SERVICE);
        return o instanceof NotificationManager ? (NotificationManager) o : null;
    }

    /** Makes the notification category, so Android's page for the app lists it. Safe to call again. */
    static void ensureChannels(Context ctx) {
        try {
            NotificationManager nm = manager(ctx);
            if (nm == null) return;
            NotificationChannel ch = new NotificationChannel(CHANNEL_UPDATES, "App updates", NotificationManager.IMPORTANCE_LOW);
            ch.setDescription("Tells you when a new version of RM Browser has been downloaded and is ready to install.");
            nm.createNotificationChannel(ch);
        } catch (RuntimeException e) {
            // no notifications is not a reason to stop the app
        }
    }

    /** Shows "Update ready". Returns false when it was not shown (notifications are off, or Android refused). */
    static boolean updateReady(Context ctx, String version) {
        try {
            NotificationManager nm = manager(ctx);
            if (nm == null || !nm.areNotificationsEnabled()) return false;
            ensureChannels(ctx);
            PendingIntent open = PendingIntent.getActivity(ctx, 0, new Intent(ctx, MainActivity.class),
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            Notification n = new Notification.Builder(ctx, CHANNEL_UPDATES)
                    .setSmallIcon(R.drawable.ic_system_update)
                    .setContentTitle("Update ready")
                    .setContentText(updateText(version))
                    .setContentIntent(open)
                    .setAutoCancel(true)
                    .build();
            nm.notify(ID_UPDATE, n);
            return true;
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** Takes "Update ready" away: the person is in the app. */
    static void clearUpdate(Context ctx) {
        try {
            NotificationManager nm = manager(ctx);
            if (nm != null) nm.cancel(ID_UPDATE);
        } catch (RuntimeException e) {
            // nothing to take away
        }
    }

    /**
     * The Notifications row in Settings. Asks Android's permission question when Android wants it and returns true (the answer
     * arrives in onRequestPermissionsResult with {@link #REQUEST_CODE}); returns false when the page can be opened at once.
     */
    static boolean askPermission(Activity act) {
        boolean granted = act.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED;
        if (!needsPermission(Build.VERSION.SDK_INT, granted)) return false;
        try {
            act.requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, REQUEST_CODE);
            return true;
        } catch (RuntimeException e) {
            return false;
        }
    }
}
