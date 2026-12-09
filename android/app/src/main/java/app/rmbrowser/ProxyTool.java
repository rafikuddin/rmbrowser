package app.rmbrowser;

import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.Socket;

/** "Unblock sites": the checks and rules for sending web pages through a proxy (SOCKS5 or HTTP). Mirrors src/proxy.rs. */
final class ProxyTool {
    private ProxyTool() {}

    /** A proxy host as typed: lower case, only letters, digits, dots and dashes (a name or an IPv4 address). */
    static String cleanHost(String raw) {
        if (raw == null) return null;
        String h = raw.trim().toLowerCase(java.util.Locale.ROOT);
        if (h.isEmpty() || h.length() > 253) return null;
        char first = h.charAt(0), last = h.charAt(h.length() - 1);
        if (first == '.' || first == '-' || last == '.' || last == '-' || h.contains("..")) return null;
        for (int i = 0; i < h.length(); i++) {
            char c = h.charAt(i);
            boolean ok = (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '.' || c == '-';
            if (!ok) return null;
        }
        return h;
    }

    /** A port from 1 to 65535, as text. */
    static String cleanPort(String raw) {
        if (raw == null) return null;
        String t = raw.trim();
        if (t.isEmpty() || t.length() > 9) return null;
        for (int i = 0; i < t.length(); i++) {
            if (t.charAt(i) < '0' || t.charAt(i) > '9') return null;
        }
        int p = Integer.parseInt(t);
        return p >= 1 && p <= 65535 ? Integer.toString(p) : null;
    }

    /** Only two kinds exist. Anything else means SOCKS5. */
    static String cleanKind(String raw) {
        return raw != null && raw.trim().equalsIgnoreCase("http") ? "http" : "socks5";
    }

    /**
     * The rules to try, best first, in the form the web view takes. The documented word for SOCKS is "socks", but
     * the engine behind it also understands "socks5", which is what Tor and WARP speak, so that comes first.
     */
    static String[] rules(String kind, String host, String port) {
        if (cleanKind(kind).equals("http")) return new String[] {"http://" + host + ":" + port};
        return new String[] {"socks5://" + host + ":" + port, "socks://" + host + ":" + port};
    }

    /** What a look at the proxy found: whether it can be used, and a sentence about it. */
    static final class Probe {
        final boolean ok;
        final String msg;

        Probe(boolean ok, String msg) {
            this.ok = ok;
            this.msg = msg;
        }
    }

    /** Looks at the proxy and says in plain words what it found. Run it off the main thread. */
    static Probe probe(String kind, String rawHost, String rawPort, int waitMs) {
        String host = cleanHost(rawHost), port = cleanPort(rawPort);
        if (host == null || port == null) return new Probe(false, "Type the address and the port of the proxy first.");
        String target = host + ":" + port;
        Socket s = new Socket();
        try {
            try {
                s.connect(new InetSocketAddress(host, Integer.parseInt(port)), waitMs);
            } catch (java.net.UnknownHostException e) {
                return new Probe(false, "Cannot find " + host + ". Check the address.");
            } catch (java.io.IOException e) {
                return new Probe(false, "Nothing answered at " + target
                        + ". Start the proxy or VPN program first, then check the address and port.");
            }
            try {
                s.setSoTimeout(waitMs);
            } catch (java.net.SocketException e) {
                // the answer below then waits for as long as the system allows
            }
            if (cleanKind(kind).equals("http")) {
                return new Probe(true, "Connected to " + target + ". Whether it lets pages through cannot be checked from here.");
            }
            try {
                OutputStream out = s.getOutputStream();
                out.write(new byte[] {5, 1, 0}); // SOCKS5 greeting: version 5, one method, "no login"
                out.flush();
                InputStream in = s.getInputStream();
                int a = in.read(), b = in.read();
                if (a == 5 && b == 0) return new Probe(true, target + " answered like a SOCKS5 proxy. It is ready to use.");
                if (a == 5) {
                    return new Probe(false, "This proxy asks for a user name and password, which RM Browser cannot send yet. "
                            + "Use one that needs no login.");
                }
            } catch (java.io.IOException e) {
                // falls through to the answer below
            }
            return new Probe(false, "Something answered at " + target + ", but it is not a SOCKS5 proxy. Try the HTTP type.");
        } finally {
            try {
                s.close();
            } catch (java.io.IOException e) {
                // nothing to do
            }
        }
    }

    /** The "Check" button: a few seconds, one sentence. */
    static String check(String kind, String host, String port) {
        return probe(kind, host, port, 4000).msg;
    }

    /** The quick look before the proxy is switched on: is it there and usable? */
    static boolean answers(String kind, String host, String port) {
        return probe(kind, host, port, 1500).ok;
    }
}
