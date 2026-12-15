package app.rmbrowser;

import android.webkit.CookieManager;
import android.webkit.WebView;

import androidx.webkit.Profile;
import androidx.webkit.ProfileStore;
import androidx.webkit.WebViewCompat;
import androidx.webkit.WebViewFeature;

import java.util.ArrayList;

/**
 * Where private tabs keep what they learn (cookies, site storage, cache): a web view profile of their own, apart from
 * the one every other tab uses. Needs a recent Android System WebView ({@code MULTI_PROFILE}).
 *
 * Every private session gets a profile with a new name, so a later private session can never see an earlier one, even
 * if Android could not delete the old one yet. Android refuses to delete a profile that was used in the running
 * program, so the old profiles are deleted the next time the app starts, before any web view exists.
 */
final class PrivateProfile {
    private static final String PREFIX = "rm_private_";

    /** The profile of the private session that is open now, or null when no private tab is open. */
    private String name;

    static boolean supported() {
        try {
            return WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE);
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** At start-up, before any web view exists: deletes what private sessions of earlier runs left behind. */
    static void purgeOld() {
        if (!supported()) return;
        try {
            ProfileStore store = ProfileStore.getInstance();
            for (String n : new ArrayList<>(store.getAllProfileNames())) {
                if (!n.startsWith(PREFIX)) continue;
                try {
                    store.deleteProfile(n);
                } catch (RuntimeException ignored) {
                    // still in use or already gone: the next start tries again
                }
            }
        } catch (RuntimeException ignored) {
            // nothing to clean
        }
    }

    boolean isOpen() {
        return name != null;
    }

    /**
     * Gives a new private web view its profile, and starts a private session if none is open.
     * Call it right after the web view is made, before anything else is done with it. Throws if it cannot.
     */
    void attach(WebView w) {
        String n = name != null ? name : PREFIX + System.currentTimeMillis();
        WebViewCompat.setProfile(w, n);
        name = n;
    }

    /** The cookies the private session holds for an address, for a download started from a private tab. */
    String cookies(String url) {
        if (name == null) return null;
        try {
            Profile p = ProfileStore.getInstance().getProfile(name);
            return p == null ? null : p.getCookieManager().getCookie(url);
        } catch (RuntimeException e) {
            return null;
        }
    }

    /**
     * The last private tab is closed. The session's cookies and site storage are cleared now, and the next private tab
     * starts a new session. The profile's files are deleted the next time the app starts.
     */
    void end() {
        String n = name;
        name = null;
        if (n == null) return;
        try {
            Profile p = ProfileStore.getInstance().getProfile(n);
            if (p != null) {
                CookieManager c = p.getCookieManager();
                c.removeAllCookies(null);
                c.flush();
                p.getWebStorage().deleteAllData();
            }
        } catch (RuntimeException ignored) {
            // best effort: the profile is dropped at the next start anyway
        }
    }
}
