package app.rmbrowser;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.IOException;
import java.net.ConnectException;
import java.net.SocketTimeoutException;
import java.net.UnknownHostException;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.TimeZone;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * The backup commands the Backup and Sync page sends (connect, back up, restore, delete...) and what each one does to the
 * phone's data. The page code is the same file the computer versions use, so the messages are the same too.
 *
 * Network work runs on worker threads. Everything that reads or changes the saved data runs on the main thread (through
 * {@link Host#ui}), so the data is never touched from two threads.
 */
final class Backup {
    /** What this class needs from the app around it. `page` is whatever the app uses to name the page that asked. */
    interface Host {
        /** Runs on the main thread. */
        void ui(Runnable r);

        /** A short message on the page that asked. */
        void toast(Object page, String msg);

        /** A message to the page that asked (it arrives as window.__recv). */
        void send(Object page, JSONObject msg);

        /** Sends the saved state to every open browser page. */
        void pushAll();

        /** Opens the sign-in address in the phone's web browser. */
        void openBrowser(String url) throws Exception;

        /** Addresses of the open tabs that are real web pages. */
        List<String> openTabUrls();

        /** Opens tabs for a restored backup (in the background). */
        void openTabs(List<String> urls);

        /** Settings were replaced by a restore: apply them (theme, text size, add-ons, home button). */
        void settingsRestored();
    }

    private final Store store;
    private final OneDrive drive;
    private final Host host;
    private final AtomicBoolean signingIn = new AtomicBoolean();
    private final AtomicBoolean working = new AtomicBoolean();

    Backup(Store store, OneDrive drive, Host host) {
        this.store = store;
        this.drive = drive;
        this.host = host;
    }

    private boolean connected() {
        String p = store.backup().optString("provider", "");
        return p.equals("OneDrive");
    }

    private static String now() {
        SimpleDateFormat f = new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", Locale.ROOT);
        f.setTimeZone(TimeZone.getTimeZone("UTC"));
        return f.format(new Date());
    }

    /** A sentence for the person, from whatever went wrong. */
    static String friendly(Exception e) {
        if (e instanceof UnknownHostException || e instanceof ConnectException || e instanceof SocketTimeoutException) {
            return "Could not reach OneDrive. Check your internet connection.";
        }
        String m = e.getMessage();
        return m == null || m.isEmpty() ? "Something went wrong." : m;
    }

    private JSONObject message(String type) {
        JSONObject m = new JSONObject();
        Store.put(m, "type", type);
        return m;
    }

    private void fail(Object page, Exception e) {
        final String text = friendly(e);
        host.ui(() -> {
            JSONObject m = message("error");
            Store.put(m, "msg", text);
            host.send(page, m);
        });
    }

    /** The data a backup holds, as chosen on the page. Call it on the main thread. */
    JSONObject makePayload() {
        JSONObject it = store.backup().optJSONObject("items");
        boolean bookmarks = it == null || it.optBoolean("bookmarks", true);
        boolean history = it != null && it.optBoolean("history", false);
        boolean tabs = it == null || it.optBoolean("tabs", true);
        boolean settings = it == null || it.optBoolean("settings", true);
        JSONArray contents = new JSONArray();
        if (bookmarks) contents.put("Bookmarks");
        if (history) contents.put("History");
        if (tabs) contents.put("Tabs");
        if (settings) contents.put("Settings");
        JSONObject p = new JSONObject();
        Store.put(p, "version", 1);
        Store.put(p, "device_id", store.deviceId());
        Store.put(p, "device_name", store.deviceName());
        Store.put(p, "os", "Android");
        Store.put(p, "created", now());
        Store.put(p, "contents", contents);
        if (bookmarks) Store.put(p, "bookmarks", store.bookmarksCopy());
        if (history) Store.put(p, "history", store.historyCopy());
        if (tabs) {
            JSONArray urls = new JSONArray();
            for (String u : host.openTabUrls()) {
                if (urls.length() < 50) urls.put(u);
            }
            Store.put(p, "tabs", urls);
        }
        if (settings) Store.put(p, "settings", store.backupSettings());
        return p;
    }

    /** Handles one command from a page. Returns false when it was not a backup command. */
    boolean handle(Object page, JSONObject v) {
        String cmd = v.optString("cmd", "");
        switch (cmd) {
            case "connect":
            case "connectTab": // a phone always uses its web browser
                connect(page);
                return true;
            case "signInCancel":
                drive.cancelSignIn();
                return true;
            case "disconnect":
                drive.signOut();
                Store.put(store.backup(), "provider", JSONObject.NULL);
                Store.put(store.backup(), "account", JSONObject.NULL);
                store.save();
                host.pushAll();
                host.toast(page, "Disconnected. Your backups stay in the account.");
                return true;
            case "backupNow":
                backupNow(page);
                return true;
            case "listBackups":
                listBackups(page);
                return true;
            case "restore":
                restore(page, v.optString("backupId", ""));
                return true;
            case "deleteBackup":
                deleteBackup(page);
                return true;
            case "setItem": {
                String key = v.optString("key", "");
                if (key.equals("bookmarks") || key.equals("history") || key.equals("tabs") || key.equals("settings")) {
                    JSONObject items = store.backup().optJSONObject("items");
                    if (items != null) Store.put(items, key, v.optBoolean("value", false));
                    store.save();
                    host.pushAll();
                }
                return true;
            }
            case "setWifi":
                Store.put(store.backup(), "wifi_only", v.optBoolean("value", false));
                store.save();
                host.pushAll();
                return true;
            case "setFrequency": {
                String f = v.optString("value", "");
                if (f.equals("Off") || f.equals("Daily") || f.equals("Weekly") || f.equals("On every change")) {
                    Store.put(store.backup(), "frequency", f);
                    store.save();
                    host.pushAll();
                }
                return true;
            }
            default:
                return false;
        }
    }

    private void connect(Object page) {
        if (!signingIn.compareAndSet(false, true)) {
            host.toast(page, "Already signing in. Finish in your browser, or press Cancel.");
            return;
        }
        host.toast(page, "Finish signing in in your browser");
        new Thread(() -> {
            String account = null;
            Exception problem = null;
            try {
                account = drive.signIn(host::openBrowser).account;
            } catch (OneDrive.Cancelled e) {
                // the person pressed Cancel: nothing to say
            } catch (IOException | RuntimeException e) {
                problem = e;
            } finally {
                signingIn.set(false);
            }
            final String who = account;
            final Exception bad = problem;
            if (who == null && bad == null) return;
            host.ui(() -> {
                if (bad != null) {
                    JSONObject m = message("error");
                    Store.put(m, "msg", friendly(bad));
                    host.send(page, m);
                    return;
                }
                Store.put(store.backup(), "provider", "OneDrive");
                Store.put(store.backup(), "account", who);
                store.save();
                host.pushAll();
                host.send(page, message("signedIn"));
            });
        }, "onedrive-signin").start();
    }

    private void backupNow(Object page) {
        if (!connected()) {
            host.toast(page, "Connect an account first.");
            return;
        }
        if (!working.compareAndSet(false, true)) {
            host.toast(page, "Please wait, another backup job is still running.");
            return;
        }
        final JSONObject payload = makePayload();
        host.toast(page, "Backing up...");
        new Thread(() -> {
            Exception problem = null;
            try {
                drive.upload(payload);
            } catch (IOException | RuntimeException e) {
                problem = e;
            } finally {
                working.set(false);
            }
            if (problem != null) {
                fail(page, problem);
                return;
            }
            host.ui(() -> {
                Store.put(store.backup(), "last_backup", Store.nowHuman());
                store.save();
                host.pushAll();
                host.toast(page, "Backup finished");
            });
        }, "onedrive-backup").start();
    }

    private void listBackups(Object page) {
        if (!connected()) return;
        new Thread(() -> {
            List<OneDrive.Meta> items;
            try {
                items = drive.list();
            } catch (IOException | RuntimeException e) {
                fail(page, e);
                return;
            }
            JSONArray list = new JSONArray();
            for (OneDrive.Meta m : items) list.put(m.toJson());
            host.ui(() -> {
                JSONObject msg = message("backups");
                Store.put(msg, "list", list);
                host.send(page, msg);
            });
        }, "onedrive-list").start();
    }

    private void restore(Object page, String backupId) {
        if (!connected() || backupId.isEmpty()) return;
        new Thread(() -> {
            JSONObject payload;
            try {
                payload = drive.download(backupId);
            } catch (IOException | RuntimeException e) {
                fail(page, e);
                return;
            }
            host.ui(() -> applyRestore(page, payload));
        }, "onedrive-restore").start();
    }

    /** Puts a downloaded backup into the phone's data. Call it on the main thread. */
    void applyRestore(Object page, JSONObject payload) {
        int added = 0;
        JSONArray bookmarks = payload.optJSONArray("bookmarks");
        if (bookmarks != null) added = store.restoreBookmarks(bookmarks);
        JSONArray history = payload.optJSONArray("history");
        if (history != null) store.restoreHistory(history);
        JSONObject settings = payload.optJSONObject("settings");
        if (settings != null) store.restoreSettings(settings);
        List<String> urls = new ArrayList<>();
        JSONArray tabs = payload.optJSONArray("tabs");
        for (int i = 0; tabs != null && i < tabs.length() && urls.size() < 10; i++) {
            Object u = tabs.opt(i);
            String clean = u instanceof String ? Store.cleanUrl((String) u) : null;
            if (clean != null && !Pages.isInternal(clean)) urls.add(clean);
        }
        store.save();
        if (settings != null) host.settingsRestored();
        if (!urls.isEmpty()) host.openTabs(urls);
        host.pushAll();
        JSONObject msg = message("restored");
        Object from = payload.opt("device_name");
        Store.put(msg, "from", from instanceof String ? (String) from : "another device");
        Store.put(msg, "added", added);
        host.send(page, msg);
    }

    private void deleteBackup(Object page) {
        if (!connected()) return;
        final String device = store.deviceId();
        new Thread(() -> {
            try {
                drive.deleteDevice(device);
            } catch (IOException | RuntimeException e) {
                fail(page, e);
                return;
            }
            host.ui(() -> {
                Store.put(store.backup(), "last_backup", JSONObject.NULL);
                store.save();
                host.pushAll();
                host.toast(page, "This device's backup was deleted");
            });
        }, "onedrive-delete").start();
    }
}
