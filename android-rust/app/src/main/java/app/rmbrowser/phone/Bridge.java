package app.rmbrowser.phone;

import android.app.Activity;
import java.io.OutputStream;
import java.io.InputStream;
import java.io.FileInputStream;
import android.provider.MediaStore;
import android.content.ContentValues;
import android.content.ContentResolver;
import android.app.DownloadManager;
import android.app.role.RoleManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.database.Cursor;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.provider.Settings;
import android.speech.RecognizerIntent;
import android.webkit.CookieManager;
import android.webkit.WebStorage;
import android.webkit.WebSettings;
import android.webkit.URLUtil;
import android.webkit.WebView;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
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

        /** Opens another screen of the phone and hands back what it answers, or null when it was closed. */
        void forResult(Intent ask, Consumer<Intent> done);

        /** The panel is over the page: Back is for it now. */
        void panelShown(boolean on);
    }

    private static final int REQUEST_DEFAULT = 41;
    /** How long the app has to be out of sight before an update goes in by itself. */
    private static final long QUIET_AFTER_MS = 60_000;
    /** A sign-in in the web browser needs the app to stay: no update for this long after one was opened. */
    private static final long SIGN_IN_MS = 15 * 60_000;

    private final Activity act;
    private final Host host;
    private final Sites sites;
    private final Fill fill;
    private final Speaker speaker;
    private final Panel panel;
    private WebView web;
    /** The selection bar one of our actions was pressed in. */
    private android.view.ActionMode selecting;
    private boolean ready;
    private volatile boolean onScreen;
    private final Handler main = new Handler(Looper.getMainLooper());
    private Runnable quietInstall;
    private long signInAt = -SIGN_IN_MS;
    private final List<String> waiting = new ArrayList<>();
    private BroadcastReceiver downloads;

    Bridge(Activity act, Host host) {
        this.act = act;
        this.host = host;
        this.sites = new Sites(act, host, this);
        this.fill = new Fill(act, this);
        this.speaker = new Speaker(act, this);
        this.panel = new Panel(act, this);
    }

    /** Implemented in Rust (app.rs). The library is loaded by wry before anything here calls it. */
    static native void event(String json);

    /** Implemented in Rust (app.rs): the script of saved passwords and addresses, for the start of every web page. */
    static native String autofillScript();

    /** Tells the browser something. Kept back until the browser has said that it listens. */
    /** The bar that shows when text is selected in a page gets the browser's own actions. */
    void selectionMenu(android.view.ActionMode mode) {
        // not for the panel's fields (the address editor): only for the page
        if (web == null || mode == null || !web.hasFocus()) return;
        final String[][] actions = {
            {"claude", "Ask Claude"}, {"search", "Search"}, {"translate", "Translate"}, {"link", "Link to highlight"}
        };
        android.view.Menu menu = mode.getMenu();
        for (int i = 0; i < actions.length; i++) {
            final String what = actions[i][0];
            menu.add(0x524d, 0x524d00 + i, 100 + i, actions[i][1]).setOnMenuItemClickListener(item -> {
                // the bar stays until the page has been read: closing it drops the selection
                selecting = mode;
                send(msg("selection", "what", what));
                return true;
            });
        }
    }

    void send(JSONObject o) {
        if (ready) {
            event(o.toString());
        } else if (waiting.size() < 50) {
            waiting.add(o.toString());
        }
    }

    /** {"ev": ev, key: value, ...} */
    /**
     * "Delete site data" of Site controls: ends the cookies the site can see. A cookie is only ended by naming the domain
     * and path it was set for, which the phone does not tell, so every one it can have been is named.
     */
    private static void clearSite(String url) {
        Uri u = Uri.parse(url);
        String host = u.getHost();
        if (host == null) return;
        CookieManager jar = CookieManager.getInstance();
        String all = jar.getCookie(url);
        if (all != null) {
            List<String> domains = new ArrayList<>();
            domains.add(""); // set for this host only
            for (String d = host; d.indexOf('.') > 0; d = d.substring(d.indexOf('.') + 1)) {
                domains.add("; Domain=" + d);
            }
            List<String> paths = new ArrayList<>();
            paths.add("/");
            StringBuilder path = new StringBuilder();
            for (String part : u.getPathSegments()) {
                path.append('/').append(Uri.encode(part));
                paths.add(path.toString());
                paths.add(path + "/");
                if (paths.size() > 20) break;
            }
            String secure = "https".equals(u.getScheme()) ? "; Secure" : "";
            for (String cookie : all.split(";")) {
                int eq = cookie.indexOf('=');
                String name = eq < 0 ? "" : cookie.substring(0, eq).trim();
                for (String domain : domains) {
                    for (String p : paths) {
                        jar.setCookie(url, name + "=; Max-Age=0; Path=" + p + domain + secure);
                    }
                }
            }
            jar.flush();
        }
        WebStorage.getInstance().deleteOrigin(u.getScheme() + "://" + u.getEncodedAuthority());
    }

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

    void panelShown(boolean on) {
        host.panelShown(on);
    }

    void panelBack() {
        panel.back(web);
    }

    void toast(String text) {
        send(msg("toast", "text", text));
    }

    /** The web view exists. wry sets up its own handlers after this call returns, so ours are added a moment later. */
    void attach(WebView view) {
        web = view;
        fill.install(view); // at once: the first page must have it
        view.post(() -> {
            sites.attach(view);
            AdBlock.attach(view);
            panel.watch(view); // sliding on the page moves the top bar
            view.getSettings().setBuiltInZoomControls(true); // pinch to zoom
            view.getSettings().setDisplayZoomControls(false); // without buttons over the page
            view.setDownloadListener((url, userAgent, contentDisposition, mimeType, length) ->
                    download(url, userAgent, contentDisposition, mimeType, null, null));
        });
    }

    /** What the web view was like before "Desktop site" was first turned on. */
    private String phoneAgent;
    private boolean phoneWide, phoneOverview;

    /**
     * "Desktop site": sites are asked for as a computer asks, and the web view follows the page's own width (it ignores
     * that otherwise) and starts zoomed out to it. Comes before the page is loaded.
     */
    private void desktopSite(boolean on) {
        if (web == null) return;
        WebSettings s = web.getSettings();
        if (phoneAgent == null) {
            phoneAgent = s.getUserAgentString();
            phoneWide = s.getUseWideViewPort();
            phoneOverview = s.getLoadWithOverviewMode();
        }
        String desktop = phoneAgent.replaceFirst("\\(Linux; Android[^)]*\\)", "(X11; Linux x86_64)")
                .replace("Version/4.0 ", "").replace(" Mobile Safari", " Safari");
        s.setUserAgentString(on ? desktop : phoneAgent);
        s.setUseWideViewPort(on || phoneWide);
        s.setLoadWithOverviewMode(on || phoneOverview);
        s.setSupportZoom(true);
        s.setBuiltInZoomControls(true); // a wide page is read by pinching
        s.setDisplayZoomControls(false);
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
                String key = DataKey.hex(act);
                event((key != null ? msg("key", "hex", key) : msg("key")).toString());
                event(msg("device", "name", Build.MODEL).toString());
                for (String s : waiting) event(s);
                waiting.clear();
                event(msg("resume").toString());
                watchDownloads();
                reportDownloads();
                reportDefault();
                break;
            case "defaultMake":
                makeDefault();
                break;
            case "defaultSettings":
                defaultAppsScreen();
                break;
            case "videoDownload":
                // the Download button on a video: the browser has checked the address and made the name
                download(o.optString("url"), o.optString("ua"), null, o.optString("mime"), o.optString("name"),
                        o.optString("referer"));
                break;
            case "videoStream": {
                // a streamed video: add where the app may write and what the site knows the browser by
                String cookie = CookieManager.getInstance().getCookie(o.optString("url"));
                send(msg("videoStream", "ask", o.optString("ask"), "dir", act.getCacheDir().getAbsolutePath(),
                        "cookie", cookie == null ? "" : cookie));
                break;
            }
            case "siteCookies": {
                // Site controls: how many cookies the site in front can see
                String url = o.optString("url");
                String all = CookieManager.getInstance().getCookie(url);
                send(msg("siteCookies", "url", url, "n", all == null || all.isEmpty() ? 0 : all.split(";").length));
                break;
            }
            case "siteClear":
                clearSite(o.optString("url"));
                break;
            case "videoStore":
                storeVideo(new File(o.optString("path")), o.optString("name"), o.optString("mime"));
                break;
            case "downloadOpen":
                openDownload(o.optLong("id"), o.optString("name"));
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
            case "panelPage":
                panel.page(o.optString("html"));
                break;
            case "panelJs":
                panel.js(o.optString("js"));
                break;
            case "panel":
                if (o.optBoolean("show")) {
                    panel.show();
                } else {
                    panel.hide(web);
                }
                break;
            case "toolbar": // the top bar leaves or returns
                panel.toolbar(o.optBoolean("hide"));
                break;
            case "keyboard": // for the box of Find in page
                panel.keyboard(web);
                break;
            case "desktop":
                desktopSite(o.optBoolean("on"));
                break;
            case "openSignIn":
                openSignIn(o.optString("url"));
                break;
            case "signInStarted": // shown in our own web view; an update must not restart the app in the middle of it
                signInAt = SystemClock.elapsedRealtime();
                break;
            case "suggest":
                fill.suggest(o.optString("host"), o.optBoolean("addr"), o.optJSONArray("items"), o.optString("theme"));
                break;
            case "netAsk":
                if (!Updater.metered(act)) send(msg("netFree"));
                break;
            case "updateReady":
                updateReady(new File(o.optString("path")), o.optString("version"), o.optBoolean("auto"));
                break;
            case "install":
                install(new File(o.optString("path")));
                break;
            case "installQuiet":
                installQuietly(new File(o.optString("path")));
                break;
            case "voice":
                voiceSearch();
                break;
            case "pageText": { // for Ask Claude: what the page says, as the script answers it
                final String kind = o.optString("kind");
                web.evaluateJavascript(o.optString("js"), value -> {
                    if (selecting != null) selecting.finish();
                    selecting = null;
                    send(msg("pageText", "kind", kind, "answer", value));
                });
                break;
            }
            case "copyText":
                ((android.content.ClipboardManager) act.getSystemService(Context.CLIPBOARD_SERVICE))
                        .setPrimaryClip(android.content.ClipData.newPlainText("RM Browser", o.optString("text")));
                break;
            case "share":
                share(o.optString("url"), o.optString("title"));
                break;
            case "speak":
                speaker.say(o.optLong("id"), o.optString("text"), o.optString("lang"));
                break;
            case "speakStop":
                speaker.stop();
                break;
            case "suggestHide":
                fill.hide();
                break;
            case "askSave":
                fill.askSave(o.optString("host"), o.optString("user"), o.optBoolean("update"));
                break;
            default:
                break;
        }
    }

    void resume() {
        onScreen = true;
        cancelQuietInstall();
        Updater.clearNotification(act);
        if (ready) {
            reportDefault();
            send(msg("resume"));
        }
    }

    void pause() {
        onScreen = false;
    }

    /** The app is out of sight (not merely behind a question of Android's). */
    void hidden() {
        if (ready) send(msg("hidden"));
    }

    void close() {
        panel.close();
        cancelQuietInstall();
        if (downloads != null) {
            try {
                act.unregisterReceiver(downloads);
            } catch (RuntimeException e) {
                // it was not registered
            }
            downloads = null;
        }
        sites.close();
        fill.close();
        speaker.close();
        ready = false;
    }

    private void open(Intent i, String otherwise) {
        try {
            act.startActivity(i);
        } catch (RuntimeException e) {
            toast(otherwise);
        }
    }

    private static final String GOOGLE_APP = "com.google.android.googlequicksearchbox";

    /**
     * The "speak now" screen of another app, which does the listening, so RM Browser needs no microphone for it.
     * Google's is asked for by name when the phone has it: the maker's own (XiaoAi on Xiaomi phones) can be the
     * one Android picks, and it fails with an error until it has been given its permissions.
     */
    private void voiceSearch() {
        Intent ask = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
                .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
                .putExtra(RecognizerIntent.EXTRA_PROMPT, "Speak to search");
        Intent google = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).setPackage(GOOGLE_APP);
        boolean useGoogle = act.getPackageManager().resolveActivity(google, 0) != null;
        if (useGoogle) ask.setPackage(GOOGLE_APP);
        try {
            host.forResult(ask, answer -> {
                ArrayList<String> heard =
                        answer == null ? null : answer.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS);
                if (heard != null && !heard.isEmpty()) {
                    send(msg("heard", "text", heard.get(0)));
                } else if (!useGoogle) {
                    toast("Nothing was heard. Allow the microphone for your phone's voice app, or install the Google app.");
                }
            });
        } catch (RuntimeException e) {
            toast("This phone has no voice search. Install or turn on the Google app.");
        }
    }

    /** The phone's own share sheet, with the address of the page. */
    private void share(String url, String title) {
        if (!url.startsWith("http://") && !url.startsWith("https://")) return;
        Intent send = new Intent(Intent.ACTION_SEND)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_TEXT, url)
                .putExtra(Intent.EXTRA_SUBJECT, title);
        open(Intent.createChooser(send, "Share link"), "No app on this phone can share a link.");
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

    /**
     * Shows the Microsoft sign-in page in the phone's web browser. When RM Browser is the default browser the link would
     * come back to RM Browser (a way Microsoft has refused), so another browser is chosen when there is one.
     */
    private void openSignIn(String url) {
        if (!url.startsWith("https://login.microsoftonline.com/")) return;
        signInAt = SystemClock.elapsedRealtime();
        Intent i = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
        try {
            PackageManager pm = act.getPackageManager();
            ResolveInfo def = pm.resolveActivity(i, PackageManager.MATCH_DEFAULT_ONLY);
            if (def != null && def.activityInfo != null && act.getPackageName().equals(def.activityInfo.packageName)) {
                Intent any = new Intent(Intent.ACTION_VIEW, Uri.parse("https://example.com/"));
                for (ResolveInfo r : pm.queryIntentActivities(any, PackageManager.MATCH_ALL)) {
                    if (r.activityInfo != null && !act.getPackageName().equals(r.activityInfo.packageName)) {
                        i.setPackage(r.activityInfo.packageName);
                        break;
                    }
                }
            }
        } catch (RuntimeException e) {
            // the plain request then
        }
        open(i, "No web browser could be opened for the sign-in.");
    }

    // ------------------------------------------------------------ updating the app

    /** A new version has been downloaded: is it one Android will take? */
    private void updateReady(File apk, String version, boolean auto) {
        new Thread(() -> {
            String why = Updater.problem(act, apk); // reads the whole file: not on the main thread
            act.runOnUiThread(() -> {
                if (why != null) {
                    send(msg("installBlocked", "message", why));
                } else if (onScreen) {
                    toast(auto && Updater.canBeQuiet(act)
                            ? "Update ready. It installs after you leave RM Browser."
                            : "Update ready. Open Settings, About RM Browser to install it.");
                } else {
                    Updater.notifyReady(act, version);
                }
            });
        }, "update-check-file").start();
    }

    /** The person pressed Install. */
    private void install(File apk) {
        if (!act.getPackageManager().canRequestPackageInstalls()) {
            toast("Allow RM Browser to install apps, then press Install again.");
            open(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + act.getPackageName())),
                    "Open your phone's Settings and allow RM Browser to install apps.");
            return;
        }
        toast("Android will ask you to confirm. RM Browser closes while it updates, then open it again.");
        new Thread(() -> {
            try {
                Updater.install(act, apk, false, null);
            } catch (Exception e) {
                act.runOnUiThread(() -> toast("Could not start the install."));
            }
        }, "update-install").start();
    }

    private void cancelQuietInstall() {
        if (quietInstall != null) main.removeCallbacks(quietInstall);
        quietInstall = null;
    }

    /** Installs without a question, once the app has been out of sight for a while. */
    private void installQuietly(File apk) {
        cancelQuietInstall();
        if (onScreen || !Updater.canBeQuiet(act)) return;
        long left = SystemClock.elapsedRealtime();
        quietInstall = () -> {
            long now = SystemClock.elapsedRealtime();
            // Android may stop a hidden app for a while: this then runs late, perhaps just as the person comes back
            if (onScreen || now - left > QUIET_AFTER_MS + 30_000 || now - signInAt < SIGN_IN_MS) return;
            AudioManager audio = (AudioManager) act.getSystemService(Context.AUDIO_SERVICE);
            if (audio != null && audio.isMusicActive()) return; // something is playing, maybe from one of the tabs
            new Thread(() -> {
                try {
                    Updater.install(act, apk, true, () -> onScreen);
                } catch (Exception e) {
                    // the Install button is still there
                }
            }, "update-quiet").start();
        };
        main.postDelayed(quietInstall, QUIET_AFTER_MS);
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
        defaultAppsScreen();
    }

    /** The phone's own list of default apps: also the way when Android no longer shows its question. */
    private void defaultAppsScreen() {
        open(new Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS),
                "Open Settings, then Apps, then Default apps, and choose RM Browser as the browser.");
    }

    // ------------------------------------------------------------ downloads

    private void download(String url, String userAgent, String contentDisposition, String mimeType,
            String fileName, String referer) {
        if (url == null || !(url.startsWith("http://") || url.startsWith("https://"))) {
            toast("This kind of download is not supported yet.");
            return;
        }
        try {
            String name = fileName != null && !fileName.isEmpty()
                    ? fileName : URLUtil.guessFileName(url, contentDisposition, mimeType);
            DownloadManager.Request r = new DownloadManager.Request(Uri.parse(url));
            if (mimeType != null && !mimeType.isEmpty()) r.setMimeType(mimeType);
            String cookie = CookieManager.getInstance().getCookie(url);
            if (cookie != null) r.addRequestHeader("Cookie", cookie);
            if (userAgent != null && !userAgent.isEmpty()) r.addRequestHeader("User-Agent", userAgent);
            if (referer != null && !referer.isEmpty()) r.addRequestHeader("Referer", referer);
            r.setTitle(name);
            r.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
            r.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name);
            DownloadManager dm = (DownloadManager) act.getSystemService(Context.DOWNLOAD_SERVICE);
            if (dm == null) {
                toast("Downloads are not available on this phone.");
                return;
            }
            long id = dm.enqueue(r);
            send(msg("download", "name", name, "id", id));
        } catch (RuntimeException e) {
            toast("Could not start the download.");
        }
    }

    /** Moves a finished video from the app's own folder into the phone's Downloads. */
    private void storeVideo(File from, String name, String mime) {
        new Thread(() -> {
            ContentResolver files = act.getContentResolver();
            Uri to = null;
            boolean ok = false;
            try (InputStream in = new FileInputStream(from)) {
                ContentValues v = new ContentValues();
                v.put(MediaStore.Downloads.DISPLAY_NAME, name);
                v.put(MediaStore.Downloads.MIME_TYPE, mime);
                v.put(MediaStore.Downloads.IS_PENDING, 1);
                to = files.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
                try (OutputStream out = files.openOutputStream(to)) {
                    byte[] piece = new byte[65536];
                    for (int n = in.read(piece); n > 0; n = in.read(piece)) out.write(piece, 0, n);
                }
                v.clear();
                v.put(MediaStore.Downloads.IS_PENDING, 0);
                files.update(to, v, null, null);
                ok = true;
            } catch (Exception e) {
                if (to != null) files.delete(to, null, null);
            }
            from.delete();
            boolean done = ok;
            act.runOnUiThread(() -> send(msg("downloadDone", "name", name, "ok", done)));
        }).start();
    }

    /** A file in the phone's Downloads that this app put there itself (a streamed video), by name. */
    private boolean openStored(String name) {
        try (Cursor c = act.getContentResolver().query(MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                new String[] {MediaStore.Downloads._ID, MediaStore.Downloads.MIME_TYPE},
                MediaStore.Downloads.DISPLAY_NAME + "=?", new String[] {name},
                MediaStore.Downloads._ID + " DESC")) {
            if (c == null || !c.moveToFirst()) return false;
            Intent view = new Intent(Intent.ACTION_VIEW);
            view.setDataAndType(Uri.withAppendedPath(MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                    String.valueOf(c.getLong(0))), c.getString(1));
            view.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            open(view, "No app on this phone can open this file.");
            return true;
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** "Open file": by Android's number for the download, or by name for entries from before that was kept. */
    private void openDownload(long id, String name) {
        try {
            DownloadManager dm = (DownloadManager) act.getSystemService(Context.DOWNLOAD_SERVICE);
            if (dm == null) return;
            Uri file = id > 0 ? dm.getUriForDownloadedFile(id) : null;
            if (file == null) {
                id = newestDownload(dm, name);
                file = id > 0 ? dm.getUriForDownloadedFile(id) : null;
            }
            if (file == null) {
                if (openStored(name)) return;
                toast("That file is not there any more.");
                return;
            }
            Intent view = new Intent(Intent.ACTION_VIEW);
            view.setDataAndType(file, dm.getMimeTypeForDownloadedFile(id));
            view.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            open(view, "No app on this phone can open this file.");
        } catch (RuntimeException e) {
            toast("Could not open the file.");
        }
    }

    private static long newestDownload(DownloadManager dm, String name) {
        long best = 0;
        try (Cursor c = dm.query(new DownloadManager.Query().setFilterByStatus(DownloadManager.STATUS_SUCCESSFUL))) {
            if (c == null) return 0;
            int id = c.getColumnIndex(DownloadManager.COLUMN_ID);
            int title = c.getColumnIndex(DownloadManager.COLUMN_TITLE);
            while (id >= 0 && title >= 0 && c.moveToNext()) {
                if (name.equals(c.getString(title))) best = Math.max(best, c.getLong(id));
            }
        }
        return best;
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
