package app.rmbrowser;

import org.json.JSONObject;

import java.io.File;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Updating the phone app, step by step: check, download, check the file, install.
 *
 * Android never lets an ordinary app install itself without asking, so "automatic" means: look about every 6 hours,
 * download a newer build when the connection is not metered, and then wait for the person to tap Install and confirm
 * in Android's own dialog. No Android classes here: the phone parts are behind {@link Host} so this can be tested.
 */
final class AppUpdate {
    interface Host {
        /** Runs r on the main thread. */
        void ui(Runnable r);

        /** The status changed: send it to the open pages. */
        void changed();

        /** A message for the person. */
        void toast(String text);

        /** The installed build number (the version code). */
        long build();

        /** Whether the person wants automatic checks and downloads. */
        boolean auto();

        /** True on mobile data and other connections that may cost money. */
        boolean metered();

        long lastCheckMs();

        void checked(long ms);

        /** Where downloaded files are kept. */
        File dir();

        long now();

        /** Null when the file is a newer RM Browser signed with this app's key; otherwise a sentence that says why not. */
        String problem(File apk);

        boolean canInstall();

        /** Opens Android's screen where the person lets this app install apps. */
        void askInstallPermission();

        /** Hands the file to Android's installer. */
        void install(File apk) throws Exception;

        /** A new version has finished downloading (called on the window's thread, after the message). */
        default void ready(String version) {}
    }

    static final long EVERY_MS = 6L * 60 * 60 * 1000;

    static final String TEST_KEY = "The newest build was signed with GitHub's throw-away test key, which changes with every build, "
            + "so Android will not accept it as an update. Set up your own signing key once (see the README); after that, "
            + "builds update by themselves. Until then, remove this app and install the new file by hand. "
            + "Removing the app deletes its data, so back up to OneDrive first.";

    private final Host host;
    private final Updater updater;
    private final AtomicBoolean busy = new AtomicBoolean();
    private volatile String status = "idle";
    private volatile String version = "";
    private volatile int percent;
    private volatile String message = "";
    private volatile File ready;
    private volatile Updater.Found found;

    AppUpdate(Host host, Updater updater) {
        this.host = host;
        this.updater = updater;
    }

    /** For the page: the same shape the computer versions send ({"status": ..., ...}). */
    JSONObject info() {
        JSONObject o = new JSONObject();
        Store.put(o, "status", status);
        switch (status) {
            case "available":
                Store.put(o, "version", version);
                Store.put(o, "manual", false);
                break;
            case "downloading":
                Store.put(o, "version", version);
                Store.put(o, "percent", percent);
                break;
            case "ready":
                Store.put(o, "version", version);
                break;
            case "error":
            case "blocked":
                Store.put(o, "message", message);
                if (!version.isEmpty()) Store.put(o, "version", version);
                break;
            default:
                break;
        }
        return o;
    }

    boolean isReady() {
        return "ready".equals(status);
    }

    boolean enabled() {
        return updater != null;
    }

    private void set(String s) {
        status = s;
        host.ui(host::changed);
    }

    /** Called when the app starts and when it comes back to the front: looks if it is time. */
    void startup() {
        if (updater == null || !host.auto()) return;
        if (!"idle".equals(status) && !"up_to_date".equals(status)) return;
        long last = host.lastCheckMs();
        long now = host.now();
        if (last > 0 && now - last < EVERY_MS && now >= last) return;
        check(false);
    }

    /** user is true when the person pressed "Check for updates". A background check fails quietly. */
    void check(boolean user) {
        if (updater == null) {
            set("off");
            return;
        }
        if (!busy.compareAndSet(false, true)) return;
        if (user) set("checking");
        Thread t = new Thread(() -> {
            boolean get = false;
            try {
                Updater.Found f = updater.check(host.build());
                host.checked(host.now());
                if (f == null) {
                    Updater.clean(host.dir());
                    ready = null;
                    found = null;
                    set("up_to_date");
                } else {
                    found = f;
                    version = f.version;
                    if (f.testKey) {
                        // Every GitHub build with a throw-away test key has its own key, so Android refuses it as an
                        // update to any installed copy. Say so now instead of downloading it to find out.
                        message = TEST_KEY;
                        set("blocked");
                    } else if (host.auto() && !host.metered()) {
                        get = true; // a connection that is free to use: get it now
                    } else {
                        set("available");
                    }
                }
            } catch (Exception e) {
                if (user) {
                    message = Updater.friendly(e);
                    set("error");
                } else {
                    set("idle");
                }
            } finally {
                busy.set(false);
            }
            if (get) download();
        }, "update-check");
        t.setDaemon(true);
        t.start();
    }

    /** Downloads the newer build that check() found. */
    void download() {
        final Updater.Found f = found;
        if (updater == null || f == null || f.testKey) return;
        if (!busy.compareAndSet(false, true)) return;
        percent = 0;
        version = f.version;
        set("downloading");
        Thread t = new Thread(() -> {
            try {
                File apk = updater.download(f, host.dir(), p -> {
                    percent = p;
                    host.ui(host::changed);
                });
                String why = host.problem(apk);
                if (why != null) {
                    //noinspection ResultOfMethodCallIgnored
                    apk.delete();
                    ready = null;
                    message = why;
                    set("blocked");
                    return;
                }
                ready = apk;
                set("ready");
                final String newVersion = version;
                host.ui(() -> {
                    host.toast("Update ready. Open Settings, About RM Browser to install it.");
                    host.ready(newVersion);
                });
            } catch (Exception e) {
                message = Updater.friendly(e);
                set("error");
            } finally {
                busy.set(false);
            }
        }, "update-download");
        t.setDaemon(true);
        t.start();
    }

    /** The person pressed Install. */
    void install() {
        final File apk = ready;
        if (!isReady() || apk == null || !apk.isFile()) return;
        if (!host.canInstall()) {
            host.toast("Allow RM Browser to install apps, then press Install again.");
            host.askInstallPermission();
            return;
        }
        Thread t = new Thread(() -> {
            try {
                host.install(apk);
                host.ui(() -> host.toast("Android will ask you to confirm. RM Browser closes while it updates, then open it again."));
            } catch (Exception e) {
                host.ui(() -> host.toast("Could not start the install. " + Updater.friendly(e)));
            }
        }, "update-install");
        t.setDaemon(true);
        t.start();
    }

    /** True when the two lists of signing certificates describe the same signer(s), in any order. */
    static boolean sameSigners(java.util.List<byte[]> a, java.util.List<byte[]> b) {
        if (a.isEmpty() || b.isEmpty() || a.size() != b.size()) return false;
        for (byte[] x : a) {
            boolean hit = false;
            for (byte[] y : b) {
                if (java.util.Arrays.equals(x, y)) {
                    hit = true;
                    break;
                }
            }
            if (!hit) return false;
        }
        return true;
    }

    /** What the person reads when Android's installer says no. Null for the statuses that need no message. */
    static String installMessage(int status, String detail) {
        String d = detail == null || detail.isEmpty() ? "" : " (" + detail + ")";
        switch (status) {
            case 0: // success
            case -1: // waiting for the person to confirm
                return null;
            case 3: // aborted: the person pressed Cancel
                return "The update was cancelled.";
            case 2: // blocked
                return "Android blocked the update" + d + ". Check that RM Browser may install apps.";
            case 5: // conflict
                return "The new version is signed with a different key, so Android will not install it over this app. "
                        + "Set up your own signing key (see the README), or remove this app and install the new file by hand.";
            case 6: // storage
                return "There is not enough space on the phone to update" + d + ".";
            case 7: // incompatible
                return "This phone cannot run the new version" + d + ".";
            case 4: // invalid
                return "Android says the update file is not valid" + d + ".";
            default:
                return "The update did not install" + d + ".";
        }
    }
}
