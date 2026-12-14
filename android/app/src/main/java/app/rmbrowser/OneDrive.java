package app.rmbrowser;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.net.URL;
import java.net.URLDecoder;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.Base64;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Sign-in and storage for OneDrive, the same way the computer versions do it: OAuth 2.0 with PKCE, the answer comes back
 * to a local port (http://localhost:PORT), and the files live in the app-only folder of the person's own OneDrive.
 * One file per device, named rm-DEVICE~NAME~OS~CODES.json, so a backup made on a computer is listed here and the other way
 * round. There is no passphrase: signing in is all it takes.
 *
 * Nothing here touches Android classes, so the whole file can be tried on a plain JVM against a pretend server.
 */
final class OneDrive {
    /** RM Browser's Microsoft application (client) ID. It is public: it is part of every sign-in address. */
    static final String CLIENT_ID = "5ec681a8-7ac2-41b6-ad32-dca011f0bb83";
    static final String AUTH_URL = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize";
    static final String TOKEN_URL = "https://login.microsoftonline.com/common/oauth2/v2.0/token";
    static final String GRAPH = "https://graph.microsoft.com/v1.0";
    /** App-folder scopes only: the browser can never see the rest of the person's files. */
    static final String SCOPE = "offline_access User.Read Files.ReadWrite.AppFolder";

    private static final int MAX_BODY = 32 * 1024 * 1024;

    /** Where the long-lived sign-in token is kept (encrypted, on this phone only). */
    interface Tokens {
        /** The saved refresh token, or null when there is none (or it can no longer be read). */
        String load();

        void save(String refreshToken) throws IOException;

        void forget();
    }

    /** Shows the sign-in page to the person (in their web browser). */
    interface Show {
        void open(String url) throws Exception;
    }

    /** Thrown when the person pressed Cancel while the sign-in was waiting. Not an error worth showing. */
    static final class Cancelled extends IOException {
        Cancelled() {
            super("Sign-in was cancelled");
        }
    }

    static final class Login {
        final String account;

        Login(String account) {
            this.account = account;
        }
    }

    /** One backup in the list: what the "Choose a backup" screen shows. */
    static final class Meta {
        final String id;
        final String deviceId;
        final String deviceName;
        final String os;
        final String created;
        final List<String> contents;

        Meta(String id, String deviceId, String deviceName, String os, String created, List<String> contents) {
            this.id = id;
            this.deviceId = deviceId;
            this.deviceName = deviceName;
            this.os = os;
            this.created = created;
            this.contents = contents;
        }

        JSONObject toJson() {
            JSONObject o = new JSONObject();
            Store.put(o, "id", id);
            Store.put(o, "device_id", deviceId);
            Store.put(o, "device_name", deviceName);
            Store.put(o, "os", os);
            Store.put(o, "created", created);
            JSONArray c = new JSONArray();
            for (String s : contents) c.put(s);
            Store.put(o, "contents", c);
            return o;
        }
    }

    private final Tokens tokens;
    private final String authUrl;
    private final String tokenUrl;
    private final String graph;
    private final int signInSeconds;
    private volatile ServerSocket pending;
    private volatile boolean cancelled;

    OneDrive(Tokens tokens) {
        this(tokens, AUTH_URL, TOKEN_URL, GRAPH, 180);
    }

    /** Other addresses are for trying the code against a pretend server. */
    OneDrive(Tokens tokens, String authUrl, String tokenUrl, String graph, int signInSeconds) {
        this.tokens = tokens;
        this.authUrl = authUrl;
        this.tokenUrl = tokenUrl;
        this.graph = graph;
        this.signInSeconds = signInSeconds;
    }

    // ------------------------------------------------------------ small helpers

    /** Percent-encoding with %20 for a space (a plus sign is not safe in a path). A tilde stays as it is. */
    static String enc(String s) {
        try {
            return URLEncoder.encode(s, "UTF-8").replace("+", "%20").replace("%7E", "~");
        } catch (java.io.UnsupportedEncodingException e) {
            throw new IllegalStateException(e);
        }
    }

    private static String form(String... kv) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i + 1 < kv.length; i += 2) {
            if (b.length() > 0) b.append('&');
            b.append(enc(kv[i])).append('=').append(enc(kv[i + 1]));
        }
        return b.toString();
    }

    private static final SecureRandom RANDOM = new SecureRandom();

    private static String rand(int bytes) {
        byte[] b = new byte[bytes];
        RANDOM.nextBytes(b);
        return Base64.getUrlEncoder().withoutPadding().encodeToString(b);
    }

    static String challenge(String verifier) {
        try {
            byte[] d = MessageDigest.getInstance("SHA-256").digest(verifier.getBytes(StandardCharsets.US_ASCII));
            return Base64.getUrlEncoder().withoutPadding().encodeToString(d);
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    static String esc(String s) {
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;").replace("'", "&#39;");
    }

    /** One line of text, cut to max characters (with an ellipsis). */
    static String oneLine(String raw, int max) {
        if (raw == null) return "";
        String joined = raw.trim().replaceAll("\\s+", " ");
        if (joined.length() <= max) return joined;
        return joined.substring(0, max) + "…";
    }

    /**
     * What the sign-in redirect said went wrong, as one sentence: the error code and, when Microsoft gave one, its
     * description. Null means nothing worth showing happened (the person only closed the window or said no).
     */
    static String signInProblem(String error, String description) {
        String code = error == null ? "" : error.trim();
        if (code.isEmpty() || code.equals("access_denied")) return null;
        code = oneLine(code, 60);
        String d = oneLine(description, 500);
        return d.isEmpty() ? code : code + ": " + d;
    }

    private static String trunc(String s, int n) {
        String t = oneLine(s, n);
        return t;
    }

    private static final class Resp {
        int code;
        String body = "";
        String location;
    }

    private static String readAll(InputStream in) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        int n;
        while ((n = in.read(buf)) > 0) {
            out.write(buf, 0, n);
            if (out.size() > MAX_BODY) throw new IOException("The answer from OneDrive is too large.");
        }
        return new String(out.toByteArray(), StandardCharsets.UTF_8);
    }

    private static Resp request(String method, String url, String bearer, String contentType, byte[] body, boolean follow)
            throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        try {
            c.setRequestMethod(method);
            c.setConnectTimeout(15000);
            c.setReadTimeout(30000);
            c.setInstanceFollowRedirects(follow);
            c.setRequestProperty("Accept", "application/json");
            if (bearer != null) c.setRequestProperty("Authorization", "Bearer " + bearer);
            if (body != null) {
                c.setDoOutput(true);
                if (contentType != null) c.setRequestProperty("Content-Type", contentType);
                c.setFixedLengthStreamingMode(body.length);
                try (OutputStream o = c.getOutputStream()) {
                    o.write(body);
                }
            }
            Resp r = new Resp();
            r.code = c.getResponseCode();
            r.location = c.getHeaderField("Location");
            InputStream in = r.code >= 400 ? c.getErrorStream() : c.getInputStream();
            if (in != null) {
                try {
                    r.body = readAll(in);
                } finally {
                    in.close();
                }
            }
            return r;
        } finally {
            c.disconnect();
        }
    }

    private static IOException httpError(Resp r) {
        return new IOException("HTTP " + r.code + ": " + trunc(r.body, 300));
    }

    private static JSONObject parse(String body) throws IOException {
        try {
            return new JSONObject(body);
        } catch (JSONException e) {
            throw new IOException("OneDrive gave an answer that could not be read.");
        }
    }

    // ------------------------------------------------------------ sign-in

    /** Stops a sign-in that is waiting for the browser. */
    void cancelSignIn() {
        cancelled = true;
        ServerSocket s = pending;
        if (s != null) {
            try {
                s.close();
            } catch (IOException e) {
                // already closed
            }
        }
    }

    void signOut() {
        tokens.forget();
    }

    /**
     * Shows the Microsoft sign-in page through {@code show} and waits for the browser to come back to this phone.
     * Blocking: call it from a worker thread.
     */
    Login signIn(Show show) throws IOException {
        cancelled = false;
        String verifier = rand(48);
        String state = rand(16);
        ServerSocket ss = new ServerSocket(0, 8, InetAddress.getByName("127.0.0.1"));
        pending = ss;
        try {
            // Microsoft expects the registered "http://localhost" loopback; the port is not compared.
            String redirect = "http://localhost:" + ss.getLocalPort();
            String auth = authUrl + "?" + form(
                    "client_id", CLIENT_ID,
                    "response_type", "code",
                    "redirect_uri", redirect,
                    "scope", SCOPE,
                    // always ask which account, so one that was signed in before is never picked silently
                    "prompt", "select_account",
                    "state", state,
                    "code_challenge", challenge(verifier),
                    "code_challenge_method", "S256");
            try {
                show.open(auth);
            } catch (Exception e) {
                throw new IOException("Could not open your browser: " + (e.getMessage() == null ? "no browser found" : e.getMessage()));
            }
            String code = waitForCode(ss, state);

            Resp r = request("POST", tokenUrl, null, "application/x-www-form-urlencoded",
                    form("client_id", CLIENT_ID, "grant_type", "authorization_code", "code", code,
                            "redirect_uri", redirect, "code_verifier", verifier).getBytes(StandardCharsets.UTF_8), false);
            if (r.code >= 400) throw httpError(r);
            JSONObject t = parse(r.body);
            String access = t.optString("access_token", "");
            String refresh = t.optString("refresh_token", "");
            if (access.isEmpty()) throw new IOException("Microsoft did not send a sign-in token.");
            if (refresh.isEmpty()) throw new IOException("The account did not allow offline access");
            Resp me = request("GET", graph + "/me", access, null, null, false);
            if (me.code >= 400) throw httpError(me);
            JSONObject u = parse(me.body);
            String account = u.optString("mail", "");
            if (account.isEmpty() || "null".equals(account)) account = u.optString("userPrincipalName", "");
            if (account.isEmpty()) account = "Microsoft account";
            tokens.save(refresh);
            return new Login(account);
        } finally {
            pending = null;
            try {
                ss.close();
            } catch (IOException e) {
                // already closed
            }
        }
    }

    /** Waits for the browser's redirect. Stray connections (an idle pre-connect, a favicon) are answered or skipped. */
    private String waitForCode(ServerSocket ss, String state) throws IOException {
        long end = System.currentTimeMillis() + signInSeconds * 1000L;
        while (true) {
            long left = end - System.currentTimeMillis();
            if (left <= 0) throw new IOException("Sign-in timed out");
            Socket s;
            try {
                ss.setSoTimeout((int) Math.min(left, Integer.MAX_VALUE));
                s = ss.accept();
            } catch (SocketTimeoutException e) {
                throw new IOException("Sign-in timed out");
            } catch (IOException e) {
                if (cancelled) throw new Cancelled();
                throw e;
            }
            try {
                s.setSoTimeout(3000);
                String first = readRequestLine(s);
                if (first == null) continue; // a connection that sent nothing
                String[] parts = first.split(" ");
                String target = parts.length >= 2 ? parts[1] : "";
                int q = target.indexOf('?');
                Map<String, String> p = q >= 0 ? params(target.substring(q + 1)) : new HashMap<String, String>();
                String path = q >= 0 ? target.substring(0, q) : target;
                if (!"GET".equals(parts[0]) || !"/".equals(path) || (!p.containsKey("code") && !p.containsKey("error"))) {
                    notFound(s);
                    continue;
                }
                if (!state.equals(p.get("state"))) {
                    reply(s, "Sign-in could not be verified", null);
                    throw new IOException("Sign-in could not be verified");
                }
                if (!p.containsKey("code")) {
                    String why = signInProblem(p.get("error"), p.get("error_description"));
                    if (why == null) {
                        reply(s, "Sign-in was cancelled", null);
                        throw new Cancelled();
                    }
                    reply(s, "Sign-in did not work", why);
                    throw new IOException(why);
                }
                reply(s, "You are signed in", null);
                return p.get("code");
            } finally {
                try {
                    s.close();
                } catch (IOException e) {
                    // nothing to do
                }
            }
        }
    }

    /** The first line of the request, after reading the whole head (so closing does not reset the browser's connection). */
    private static String readRequestLine(Socket s) throws IOException {
        InputStream in = s.getInputStream();
        ByteArrayOutputStream head = new ByteArrayOutputStream();
        int last4 = 0;
        try {
            int c;
            while ((c = in.read()) >= 0) {
                head.write(c);
                last4 = (last4 << 8) | (c & 0xff);
                if (last4 == 0x0d0a0d0a || head.size() > 8192) break;
            }
        } catch (SocketTimeoutException e) {
            // use what has arrived
        }
        String text = new String(head.toByteArray(), StandardCharsets.ISO_8859_1);
        int nl = text.indexOf('\n');
        if (nl < 0) return text.trim().isEmpty() ? null : text.trim();
        String line = text.substring(0, nl).trim();
        return line.isEmpty() ? null : line;
    }

    private static Map<String, String> params(String query) {
        Map<String, String> out = new HashMap<>();
        for (String pair : query.split("&")) {
            if (pair.isEmpty()) continue;
            int eq = pair.indexOf('=');
            String k = eq < 0 ? pair : pair.substring(0, eq);
            String v = eq < 0 ? "" : pair.substring(eq + 1);
            try {
                out.put(URLDecoder.decode(k, "UTF-8"), URLDecoder.decode(v, "UTF-8"));
            } catch (Exception e) {
                // a broken piece is skipped
            }
        }
        return out;
    }

    private static void notFound(Socket s) {
        try {
            OutputStream o = s.getOutputStream();
            o.write("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".getBytes(StandardCharsets.US_ASCII));
            o.flush();
        } catch (IOException e) {
            // the browser went away
        }
    }

    /** The page the browser lands on. `detail` (why it failed) is shown as text, never as markup. */
    private static void reply(Socket s, String title, String detail) {
        String more = detail == null ? "" : "<p>" + esc(detail) + "</p>";
        String html = "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\">"
                + "<title>RM Browser</title><body style=\"font-family:system-ui,sans-serif;max-width:30rem;margin:3rem auto;padding:0 1rem\">"
                + "<h2>" + esc(title) + "</h2>" + more
                + "<p>Go back to RM Browser to carry on.</p>"
                + "<p><a href=\"rmbrowser://done\" style=\"display:inline-block;padding:.7rem 1.2rem;border-radius:.6rem;"
                + "background:#0b6e5f;color:#fff;text-decoration:none\">Open RM Browser</a></p>"
                + "<script>setTimeout(function(){location.href='rmbrowser://done'},400)</script>";
        byte[] b = html.getBytes(StandardCharsets.UTF_8);
        String head = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: " + b.length
                + "\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n";
        try {
            OutputStream o = s.getOutputStream();
            o.write(head.getBytes(StandardCharsets.US_ASCII));
            o.write(b);
            o.flush();
        } catch (IOException e) {
            // the browser went away
        }
    }

    // ------------------------------------------------------------ tokens

    /** Trades the saved refresh token for a short-lived access token. */
    String accessToken() throws IOException {
        String refresh = tokens.load();
        if (refresh == null || refresh.isEmpty()) throw new IOException("You are signed out. Connect your account again.");
        Resp r = request("POST", tokenUrl, null, "application/x-www-form-urlencoded",
                form("client_id", CLIENT_ID, "grant_type", "refresh_token", "refresh_token", refresh, "scope", SCOPE)
                        .getBytes(StandardCharsets.UTF_8), false);
        if (r.code >= 400) {
            if (r.body.contains("invalid_grant")) throw new IOException("You are signed out. Connect your account again.");
            throw httpError(r);
        }
        JSONObject t = parse(r.body);
        String access = t.optString("access_token", "");
        if (access.isEmpty()) throw new IOException("Microsoft did not send a sign-in token.");
        String next = t.optString("refresh_token", "");
        if (!next.isEmpty() && !next.equals(refresh)) {
            try {
                tokens.save(next);
            } catch (IOException e) {
                // the old one still works for now
            }
        }
        return access;
    }

    // ------------------------------------------------------------ files in the app folder

    static String slug(String s) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            b.append(Character.isLetterOrDigit(c) || c == '-' || c == '_' ? c : '-');
        }
        return b.toString();
    }

    /** b = bookmarks, h = history, t = tabs, s = settings (the first letter of each, in lower case). */
    static String codes(List<String> contents) {
        StringBuilder b = new StringBuilder();
        for (String c : contents) {
            if (!c.isEmpty()) b.append(Character.toLowerCase(c.charAt(0)));
        }
        return b.toString();
    }

    static Meta parseMeta(JSONObject item) {
        if (item == null) return null;
        String name = item.optString("name", "");
        String id = item.optString("id", "");
        if (id.isEmpty() || !name.startsWith("rm-") || !name.endsWith(".json")) return null;
        String stem = name.substring(3, name.length() - 5);
        String[] parts = stem.split("~", -1);
        if (parts.length < 4) return null;
        List<String> contents = new ArrayList<>();
        for (char c : parts[3].toCharArray()) {
            if (c == 'b') contents.add("Bookmarks");
            else if (c == 'h') contents.add("History");
            else if (c == 't') contents.add("Tabs");
            else if (c == 's') contents.add("Settings");
        }
        return new Meta(id, parts[0], parts[1].replace('-', ' '), parts[2], item.optString("lastModifiedDateTime", ""), contents);
    }

    private List<Meta> listWith(String at) throws IOException {
        List<Meta> out = new ArrayList<>();
        String url = graph + "/me/drive/special/approot/children?$select=id,name,lastModifiedDateTime";
        for (int page = 0; page < 20 && url != null; page++) {
            Resp r = request("GET", url, at, null, null, false);
            if (r.code >= 400) throw httpError(r);
            JSONObject j = parse(r.body);
            JSONArray v = j.optJSONArray("value");
            for (int i = 0; v != null && i < v.length(); i++) {
                Meta m = parseMeta(v.optJSONObject(i));
                if (m != null) out.add(m);
            }
            String next = j.optString("@odata.nextLink", "");
            // the token is only ever sent to Microsoft Graph
            url = !next.isEmpty() && next.startsWith(graph) ? next : null;
        }
        return out;
    }

    /** All backups in the account, newest first. */
    List<Meta> list() throws IOException {
        List<Meta> items = listWith(accessToken());
        Collections.sort(items, (a, b) -> b.created.compareTo(a.created));
        return items;
    }

    private void delete(String at, String id) throws IOException {
        Resp r = request("DELETE", graph + "/me/drive/items/" + enc(id), at, null, null, false);
        if (r.code >= 400 && r.code != 404) throw httpError(r);
    }

    /** Removes the backups that belong to one device. Other devices' backups stay. */
    void deleteDevice(String deviceId) throws IOException {
        String at = accessToken();
        for (Meta m : listWith(at)) {
            if (m.deviceId.equals(deviceId)) delete(at, m.id);
        }
    }

    /**
     * Saves this device's backup. The new file is written first and the old one removed after it, so a failed upload never
     * leaves the device without a backup. (The file name carries the details, so a changed list of contents is a new name.)
     */
    void upload(JSONObject payload) throws IOException {
        String at = accessToken();
        String deviceId = payload.optString("device_id", "");
        if (deviceId.isEmpty()) throw new IOException("This device has no id.");
        List<String> contents = new ArrayList<>();
        JSONArray c = payload.optJSONArray("contents");
        for (int i = 0; c != null && i < c.length(); i++) contents.add(c.optString(i, ""));
        String name = "rm-" + deviceId + "~" + slug(payload.optString("device_name", "phone")) + "~"
                + slug(payload.optString("os", "Android")) + "~" + codes(contents) + ".json";
        Resp r = request("PUT", graph + "/me/drive/special/approot:/" + enc(name) + ":/content", at, "application/json",
                payload.toString().getBytes(StandardCharsets.UTF_8), false);
        if (r.code >= 400) throw httpError(r);
        String newId = parse(r.body).optString("id", "");
        for (Meta m : listWith(at)) {
            if (m.deviceId.equals(deviceId) && !m.id.equals(newId)) delete(at, m.id);
        }
    }

    /** One backup's contents. */
    JSONObject download(String id) throws IOException {
        String at = accessToken();
        // Graph answers with a redirect to a pre-signed link, which must not receive the token.
        Resp r = request("GET", graph + "/me/drive/items/" + enc(id) + "/content", at, null, null, false);
        if (r.code >= 300 && r.code < 400 && r.location != null && !r.location.isEmpty()) {
            String want = graph.startsWith("https://") ? "https://" : "http://";
            if (!r.location.toLowerCase(Locale.ROOT).startsWith(want)) throw new IOException("OneDrive sent the file to an address that is not safe.");
            r = request("GET", r.location, null, null, null, true);
        }
        if (r.code >= 400) throw httpError(r);
        return parse(r.body);
    }
}
