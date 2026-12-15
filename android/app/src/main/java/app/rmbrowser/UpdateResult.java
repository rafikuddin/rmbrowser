package app.rmbrowser;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.os.Parcelable;
import android.widget.Toast;

/** Android's answer to an install started by {@link Installer#install}. */
public class UpdateResult extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            // Android wants the person to confirm: show its own dialog.
            Parcelable p = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (p instanceof Intent) {
                Intent confirm = (Intent) p;
                confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                try {
                    context.startActivity(confirm);
                } catch (RuntimeException e) {
                    Toast.makeText(context, "Open RM Browser and press Install again.", Toast.LENGTH_LONG).show();
                }
            }
            return;
        }
        String text = AppUpdate.installMessage(status, intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
        if (text != null) Toast.makeText(context, text, Toast.LENGTH_LONG).show();
    }
}
