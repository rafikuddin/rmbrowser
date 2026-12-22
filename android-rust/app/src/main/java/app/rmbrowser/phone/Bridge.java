package app.rmbrowser.phone;

import android.app.Activity;
import android.app.DownloadManager;
import android.app.role.RoleManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.provider.Settings;
import android.webkit.CookieManager;
import android.webkit.URLUtil;
import android.webkit.WebView;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

/**
 * The Android side of RM Browser. The browser itself is the Rust program; this class only makes the calls that Android
 * offers to Java alone. Rust sends a line of JSON with "do" (see {@link #run}); this class answers with a line with "ev"
 * through {@link #event}. Web pages cannot reach either of them. Everything here runs on the main thread.
 */
final class Bridge {
    /** What the activity does for this class. */
    interface Host {
        void ask(String[] permissions, Consumer<Boolean> done);
    }

    private static final int REQUEST_DEFAULT = 41;

    private final Activity act;
    private final Host host;
    private final Sites sites;
    private WebView web;
    private boolean ready;
    private final List<String> waiting = new ArrayList<>();
    private BroadcastReceiver downloads;

    Bridge(Activity act, Host host) {
        this.act = act;
        this.host = host;
        this.sites = new Sites(act, host, this);
    }

    /** Implemented in Rust (app.rs). The library is loaded by wry before anything here calls it. */
    static native void event(String json);

    /** Tells the browser something. Kept back until the browser has said that it listens. */
    void send(JSONObject o) {
        if (ready) {
            event(o.toString());
        } else if (waiting.size() < 50) {
            waiting.add(o.toString());
        }
    }

    /** {"ev": ev, key: value, ...} */
    static JSONObject msg(String ev, Object... pairs) {
        JSONObject o = new JSONObject();
        try {
            o.put("ev", ev);
            for (int i = 0; i + 1 < pairs.length; i += 2) o.put((String) pairs[i], pairs[i + 1]);
        } catch (JSONException e) {
            // only plain text and numbers are put in, which always works
        }
        return o;
    }

    void toast(String text) {
        send(msg("toast", "text", text));
    }

    /** The web view exists. wry sets up its own handlers after this call returns, so ours are added a moment later. */
    void attach(WebView view) {
        web = view;
        view.post(() -> {
            sites.attach(view);
            view.setDownloadListener((url, userAgent, contentDisposition, mimeType, length) ->
                    download(url, userAgent, contentDisposition, mimeType));
        });
    }

    /** The app was opened, or brought forward, with a web link. */
    void intent(Intent i) {
        if (i == null || !Intent.ACTION_VIEW.equals(i.getAction())) return;
        // not again when Android starts the app over from the list of recent apps
        if ((i.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return;
        String url = i.getDataString();
        if (url != null && (url.startsWith("http://") || url.startsWith("https://"))) send(msg("open", "url", url));
    }

    /** A request of the browser. */
    void run(String json) {
        JSONObject o;
        try {
            o = new JSONObject(json);
        } catch (JSONException e) {
            return;
        }
        switch (o.optString("do")) {
            case "ready":
                ready = true;
                for (String s : waiting) event(s);
                waiting.clear();
                watchDownloads();
                reportDownloads();
                reportDefault();
                break;
            case "defaultMake":
                makeDefault();
                break;
            case "openDownloads":
                open(new Intent(DownloadManager.ACTION_VIEW_DOWNLOADS), "Open the Downloads app to see your files.");
                break;
            case "appSettings":
                open(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + act.getPackageName())),
                        "Open your phone's Settings, then Apps, then RM Browser.");
                break;
            case "notifSettings":
                notificationSettings();
                break;
            case "cookies":
                if (web != null) CookieManager.getInstance().setAcceptThirdPartyCookies(web, o.optBoolean("allow"));
                break;
            case "permAsk":
                sites.ask(o.optLong("id"), o.optString("text"), o.optBoolean("remember"));
                break;
            case "permResult":
                sites.result(o.optLong("id"), o.optBoolean("allow"));
                break;
            default:
                break;
        }
    }

    void resume() {
        if (ready) reportDefault();
    }

    void close() {
        if (downloads != null) {
            try {
                act.unregisterReceiver(downloads);
            } catch (RuntimeException e) {
                // it was not registered
            }
            downloads = null;
        }
        sites.close();
        ready = false;
    }

    private void open(Intent i, String otherwise) {
        try {
            act.startActivity(i);
        } catch (RuntimeException e) {
            toast(otherwise);
        }
    }

    private void notificationSettings() {
        Runnable page = () -> open(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                        .putExtra(Settings.EXTRA_APP_PACKAGE, act.getPackageName()),
                "Open your phone's Settings, then Apps, then RM Browser, then Notifications.");
        if (Build.VERSION.SDK_INT >= 33) {
            host.ask(new String[] {"android.permission.POST_NOTIFICATIONS"}, yes -> page.run());
        } else {
            page.run();
        }
    }

    // ------------------------------------------------------------ default browser

    private void reportDefault() {
        boolean is = false;
        try {
            RoleManager rm = (RoleManager) act.getSystemService(Context.ROLE_SERVICE);
            is = rm != null && rm.isRoleAvailable(RoleManager.ROLE_BROWSER) && rm.isRoleHeld(RoleManager.ROLE_BROWSER);
        } catch (RuntimeException e) {
            // treated as not the default: the menu then offers to make it so
        }
        send(msg("default", "is", is));
    }

    /** Android shows its own question; RM Browser cannot answer it. */
    private void makeDefault() {
        try {
            RoleManager rm = (RoleManager) act.getSystemService(Context.ROLE_SERVICE);
            if (rm != null && rm.isRoleAvailable(RoleManager.ROLE_BROWSER) && !rm.isRoleHeld(RoleManager.ROLE_BROWSER)) {
                act.startActivityForResult(rm.createRequestRoleIntent(RoleManager.ROLE_BROWSER), REQUEST_DEFAULT);
                return;
            }
        } catch (RuntimeException e) {
            // the settings screen then
        }
        open(new Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS),
                "Open Settings, then Apps, then Default apps, and choose RM Browser as the browser.");
    }

    // ------------------------------------------------------------ downloads

    private void download(String url, String userAgent, String contentDisposition, String mimeType) {
        if (url == null || !(url.startsWith("http://") || url.startsWith("https://"))) {
            toast("This kind of download is not supported yet.");
            return;
        }
        try {
            String name = URLUtil.guessFileName(url, contentDisposition, mimeType);
            DownloadManager.Request r = new DownloadManager.Request(Uri.parse(url));
            if (mimeType != null && !mimeType.isEmpty()) r.setMimeType(mimeType);
            String cookie = CookieManager.getInstance().getCookie(url);
            if (cookie != null) r.addRequestHeader("Cookie", cookie);
            if (userAgent != null) r.addRequestHeader("User-Agent", userAgent);
            r.setTitle(name);
            r.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
            r.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name);
            DownloadManager dm = (DownloadManager) act.getSystemService(Context.DOWNLOAD_SERVICE);
            if (dm == null) {
                toast("Downloads are not available on this phone.");
                return;
            }
            dm.enqueue(r);
            send(msg("download", "name", name));
        } catch (RuntimeException e) {
            toast("Could not start the download.");
        }
    }

    private void watchDownloads() {
        if (downloads != null) return;
        downloads = new BroadcastReceiver() {
            @Override
            public void onReceive(Context context, Intent intent) {
                reportDownloads();
            }
        };
        IntentFilter f = new IntentFilter(DownloadManager.ACTION_DOWNLOAD_COMPLETE);
        // the message comes from the phone's download app, which is another app: the receiver has to be exported
        if (Build.VERSION.SDK_INT >= 33) {
            act.registerReceiver(downloads, f, Context.RECEIVER_EXPORTED);
        } else {
            act.registerReceiver(downloads, f);
        }
    }

    /** Says which of this app's downloads have finished. The browser ignores the ones it already knows about. */
    private void reportDownloads() {
        try {
            DownloadManager dm = (DownloadManager) act.getSystemService(Context.DOWNLOAD_SERVICE);
            if (dm == null) return;
            try (Cursor c = dm.query(new DownloadManager.Query()
                    .setFilterByStatus(DownloadManager.STATUS_SUCCESSFUL | DownloadManager.STATUS_FAILED))) {
                if (c == null) return;
                int title = c.getColumnIndex(DownloadManager.COLUMN_TITLE);
                int status = c.getColumnIndex(DownloadManager.COLUMN_STATUS);
                while (title >= 0 && status >= 0 && c.moveToNext()) {
                    send(msg("downloadDone", "name", c.getString(title),
                            "ok", c.getInt(status) == DownloadManager.STATUS_SUCCESSFUL));
                }
            }
        } catch (RuntimeException e) {
            // the list stays as it is
        }
    }
}
