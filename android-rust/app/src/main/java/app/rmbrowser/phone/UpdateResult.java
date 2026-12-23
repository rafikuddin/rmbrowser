package app.rmbrowser.phone;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.os.Parcelable;
import android.widget.Toast;

/** Android's answer to an install started by {@link Updater#install}. */
public class UpdateResult extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (status == PackageInstaller.STATUS_SUCCESS) return;
        if (intent.getBooleanExtra("quiet", false)) {
            // nobody asked for this install, so nothing pops up: the Install button in Settings is still there
            Updater.quietRefused = true;
            if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                try {
                    context.getPackageManager().getPackageInstaller()
                            .abandonSession(intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1));
                } catch (RuntimeException e) {
                    // already gone
                }
            }
            return;
        }
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            // Android wants the person to confirm: show its own question
            Parcelable p = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (p instanceof Intent) {
                Intent confirm = (Intent) p;
                confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                try {
                    context.startActivity(confirm);
                } catch (RuntimeException e) {
                    say(context, "Open RM Browser and press Install again.");
                }
            }
            return;
        }
        if (status == PackageInstaller.STATUS_FAILURE_ABORTED) {
            say(context, "The update was cancelled.");
        } else if (status == PackageInstaller.STATUS_FAILURE_STORAGE) {
            say(context, "There is not enough space on the phone to update.");
        } else {
            String detail = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE);
            say(context, "The update did not install" + (detail == null || detail.isEmpty() ? "." : " (" + detail + ")."));
        }
    }

    private static void say(Context context, String text) {
        Toast.makeText(context, text, Toast.LENGTH_LONG).show();
    }
}
