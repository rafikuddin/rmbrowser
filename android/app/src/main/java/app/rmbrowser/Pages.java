package app.rmbrowser;

import android.content.Context;
import android.net.Uri;
import android.webkit.WebResourceResponse;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.UnsupportedEncodingException;
import java.net.URLEncoder;
import java.util.HashMap;
import java.util.Map;

/**
 * The pages the browser draws itself (new tab, settings, history, bookmarks, downloads, help) are one file,
 * pages.html, served from https://app.localhost. Nothing is sent over the network for them: the web view asks
 * for the address and this class answers from the app itself.
 */
final class Pages {
    static final String ORIGIN = "https://app.localhost";
    private static final String[] ROUTES = {"newtab", "settings", "history", "bookmarks", "downloads", "help", "welcome", "private", "passwords", "addresses"};

    // What the internal pages are allowed to do: run their own inline script and show their own logo. Nothing
    // else, and no other site can put them in a frame.
    private static final String CSP = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; "
            + "img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

    private Pages() {
    }

    static boolean isInternal(String url) {
        return url != null && (url.equals(ORIGIN) || url.startsWith(ORIGIN + "/"));
    }

    static boolean isWeb(String url) {
        return url != null && (url.startsWith("http://") || url.startsWith("https://")) && !isInternal(url);
    }

    private static boolean known(String route) {
        for (String r : ROUTES) {
            if (r.equals(route)) return true;
        }
        return false;
    }

    /** The first part of the path of an internal address: "settings" for https://app.localhost/settings#backup. */
    static String route(String url) {
        if (!isInternal(url)) return "";
        String rest = url.substring(ORIGIN.length());
        int end = rest.length();
        for (int i = 1; i < rest.length(); i++) {
            char c = rest.charAt(i);
            if (c == '/' || c == '#' || c == '?') {
                end = i;
                break;
            }
        }
        String r = rest.startsWith("/") ? rest.substring(1, Math.max(1, end)) : "";
        return r.isEmpty() ? "newtab" : r;
    }

    /** "settings#backup" (from about:settings#backup) to the real address. */
    static String internal(String p) {
        String hash = "";
        int h = p.indexOf('#');
        if (h >= 0) {
            hash = p.substring(h);
            p = p.substring(0, h);
        }
        int q = p.indexOf('?');
        if (q >= 0) p = p.substring(0, q);
        p = p.replace("/", "");
        // about:extensions is the Extensions section of the settings page
        if (p.equals("extensions")) {
            p = "settings";
            hash = "#extensions";
        }
        if (!known(p)) {
            p = "newtab";
            hash = "";
        }
        return ORIGIN + "/" + p + hash;
    }

    /** What the address bar shows: nothing on the new tab page, about:settings for the settings page. */
    static String display(String url) {
        if (url == null) return "";
        if (!isInternal(url)) return url;
        String r = route(url);
        return r.equals("newtab") || r.equals("private") ? "" : "about:" + r;
    }

    /** Turns what was typed into an address to load. Same rules as the desktop program. */
    static String resolve(String text, Store store) {
        String t = text == null ? "" : text.trim();
        if (t.isEmpty()) return null;
        if (t.startsWith("about:")) {
            String p = t.substring(6);
            // the private tab's start page belongs to private tabs only; typed in another tab it is just the new tab page
            if (p.replace("/", "").startsWith("private")) p = "newtab";
            return internal(p);
        }
        if (t.startsWith("http://")) {
            String rest = t.substring(7);
            boolean local = rest.startsWith("localhost") || rest.startsWith("127.0.0.1");
            if (store.flag("https_only") && !local) return "https://" + rest;
            return t;
        }
        if (t.startsWith("https://")) return t;
        if (t.indexOf(' ') < 0 && t.indexOf('.') >= 0 && !t.endsWith(".")) return "https://" + t;
        return searchUrl(t, store);
    }

    /** The address of a search for these words with the person's search engine, whatever the words look like (a suggestion such as "node.js" is a search, not a site). */
    static String searchUrl(String text, Store store) {
        String t = text == null ? "" : text.trim();
        if (t.isEmpty()) return null;
        String q;
        try {
            q = URLEncoder.encode(t, "UTF-8");
        } catch (UnsupportedEncodingException e) {
            return null;
        }
        String base;
        switch (store.setting("engine")) {
            case "Bing":
                base = "https://www.bing.com/search?q=";
                break;
            case "Ecosia":
                base = "https://www.ecosia.org/search?q=";
                break;
            case "DuckDuckGo":
                base = "https://duckduckgo.com/?q=";
                break;
            default:
                base = "https://www.google.com/search?q=";
        }
        return base + q;
    }

    /**
     * Answers a request for https://app.localhost/... from inside the app, or returns null for any other address.
     * Runs on a background thread, so it only reads files and never touches the browser's state.
     */
    static WebResourceResponse serve(Context ctx, Uri uri) {
        if (!"https".equals(uri.getScheme()) || !"app.localhost".equals(uri.getHost())) return null;
        String path = uri.getPath();
        if (path == null || path.isEmpty() || path.equals("/")) path = "/newtab";
        try {
            if (path.equals("/logo.png")) {
                InputStream in = ctx.getResources().openRawResource(R.raw.logo);
                return response("image/png", 200, "OK", in, false);
            }
            if (known(path.substring(1))) {
                InputStream in = ctx.getAssets().open("pages.html");
                return response("text/html", 200, "OK", in, true);
            }
        } catch (IOException | RuntimeException e) {
            // fall through to the "not found" answer
        }
        return response("text/plain", 404, "Not Found", new ByteArrayInputStream("Not found".getBytes()), false);
    }

    /** The answer for a request the add-ons blocked: empty, and not successful, so the page sees it as a failed load. */
    static WebResourceResponse blocked() {
        return response("text/plain", 403, "Blocked", new ByteArrayInputStream(new byte[0]), false);
    }

    private static WebResourceResponse response(String mime, int code, String reason, InputStream data, boolean page) {
        Map<String, String> headers = new HashMap<>();
        headers.put("Cache-Control", "no-store");
        headers.put("X-Content-Type-Options", "nosniff");
        if (page) headers.put("Content-Security-Policy", CSP);
        return new WebResourceResponse(mime, "utf-8", code, reason, headers, data);
    }
}
