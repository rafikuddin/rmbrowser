package app.rmbrowser;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;

/** Asks Google Translate for one answer. It only talks to Google's translation address, and does not follow redirects. */
final class HttpFetcher implements PageTranslate.Fetcher {
    private static final int MAX_BYTES = 2_000_000;

    @Override
    public String get(String url) throws Exception {
        if (url == null || !url.startsWith(PageTranslate.ENDPOINT + "?")) throw new Exception("Translating failed.");
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        try {
            c.setConnectTimeout(8000);
            c.setReadTimeout(15000);
            c.setInstanceFollowRedirects(false);
            c.setRequestProperty("User-Agent", "Mozilla/5.0 (compatible; RMBrowser)");
            c.setRequestProperty("Accept", "application/json,text/plain,*/*");
            int code = c.getResponseCode();
            if (code == 429 || code == 503) throw new Exception("Google Translate is busy. Try again in a minute.");
            if (code != 200) throw new Exception("Google Translate said no (error " + code + ").");
            try (InputStream in = c.getInputStream()) {
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) > 0) {
                    out.write(buf, 0, n);
                    if (out.size() > MAX_BYTES) throw new Exception("Google Translate sent too much.");
                }
                return new String(out.toByteArray(), StandardCharsets.UTF_8);
            }
        } finally {
            c.disconnect();
        }
    }
}
