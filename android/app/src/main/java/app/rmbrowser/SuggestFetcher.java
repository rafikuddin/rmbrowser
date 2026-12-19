package app.rmbrowser;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

/** Asks a search engine for suggestions. Connects only to the addresses {@link SuggestSource#allowed} lets through, sends no cookies and follows no redirects. */
final class SuggestFetcher implements SuggestSource.Fetcher {
    private static final int MAX_BYTES = 64 * 1024;

    @Override
    public String get(String url) throws Exception {
        if (!SuggestSource.allowed(url)) throw new Exception("not a suggestion address");
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        try {
            c.setConnectTimeout(3000);
            c.setReadTimeout(3000);
            c.setInstanceFollowRedirects(false);
            c.setUseCaches(false);
            c.setRequestProperty("User-Agent", "Mozilla/5.0 (compatible; RMBrowser)");
            c.setRequestProperty("Accept", "application/json,*/*");
            if (c.getResponseCode() != 200) throw new Exception("no suggestions");
            Charset cs = charset(c.getContentType());
            try (InputStream in = c.getInputStream()) {
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                byte[] buf = new byte[4096];
                int n;
                while ((n = in.read(buf)) > 0) {
                    out.write(buf, 0, n);
                    if (out.size() > MAX_BYTES) throw new Exception("too much");
                }
                return new String(out.toByteArray(), cs);
            }
        } finally {
            c.disconnect();
        }
    }

    /** The charset named in a Content-Type header, else UTF-8. */
    static Charset charset(String contentType) {
        if (contentType != null) {
            for (String part : contentType.split(";")) {
                String p = part.trim();
                if (p.toLowerCase(java.util.Locale.ROOT).startsWith("charset=")) {
                    try {
                        return Charset.forName(p.substring(8).trim().replace("\"", ""));
                    } catch (RuntimeException e) {
                        return StandardCharsets.UTF_8;
                    }
                }
            }
        }
        return StandardCharsets.UTF_8;
    }
}
