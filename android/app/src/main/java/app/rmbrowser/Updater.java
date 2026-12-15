package app.rmbrowser;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;
import java.util.regex.Pattern;

/**
 * Looks for a newer build and downloads it. No Android classes here, so it can be tested on a computer.
 *
 * Every build made on GitHub is published as the release "latest" together with update.json (the same file the
 * computer versions read). It lists the files of that build with their SHA-256. This class reads it, compares the build
 * number with the installed one, downloads the APK and checks the SHA-256 before anything is installed.
 */
final class Updater {
    /** What update.json says about the phone file of a newer build. */
    static final class Found {
        final String version;
        final long build;
        final String name;
        final String url;
        final String sha256;
        final long size;
        /** True when GitHub signed this file with a throw-away test key: no installed copy can be updated with it. */
        final boolean testKey;

        Found(String version, long build, String name, String url, String sha256, long size, boolean testKey) {
            this.version = version;
            this.build = build;
            this.name = name;
            this.url = url;
            this.sha256 = sha256;
            this.size = size;
            this.testKey = testKey;
        }
    }

    interface Progress {
        void percent(int p);
    }

    private static final Pattern REPO = Pattern.compile("[A-Za-z0-9_.-]{1,100}/[A-Za-z0-9_.-]{1,100}");
    private static final Pattern APK_NAME = Pattern.compile("[A-Za-z0-9][A-Za-z0-9._-]{0,100}\\.apk");
    private static final Pattern SHA = Pattern.compile("[0-9a-fA-F]{64}");
    private static final int MAX_JSON = 256 * 1024;
    /** No real build of this app is anywhere near this size. */
    static final long MAX_APK = 200L * 1024 * 1024;

    private final String base;

    /** For tests: the folder that holds update.json and the files, without a trailing slash. */
    Updater(String base) {
        this.base = base;
    }

    /** The updater for "owner/repo" on GitHub, or null when the text is not a repository name. */
    static Updater forRepo(String repo) {
        if (repo == null || !REPO.matcher(repo).matches()) return null;
        return new Updater("https://github.com/" + repo + "/releases/download/latest");
    }

    /** Asks for the newest build. Null means the installed build is the newest, or the newest has no phone file. */
    Found check(long installedBuild) throws IOException {
        byte[] body = readSmall(base + "/update.json");
        JSONObject m;
        try {
            m = new JSONObject(new String(body, StandardCharsets.UTF_8));
        } catch (Exception e) {
            throw new IOException("The update list could not be read.");
        }
        long build = m.optLong("build", 0);
        if (build <= installedBuild) return null;
        JSONObject files = m.optJSONObject("files");
        JSONObject f = files == null ? null : files.optJSONObject("android");
        // A newer build exists but has no phone file (for example its phone build failed): nothing to do.
        if (f == null) return null;
        String name = f.optString("name", "");
        String sha = f.optString("sha256", "");
        if (!APK_NAME.matcher(name).matches()) throw new IOException("The update list names a file this app does not accept.");
        if (!SHA.matcher(sha).matches()) throw new IOException("The update list has no checksum for the phone file.");
        String version = m.optString("version", "");
        if (version.length() > 40) version = version.substring(0, 40);
        long size = f.optLong("size", 0);
        return new Found(version, build, name, base + "/" + name, sha.toLowerCase(Locale.ROOT), size, f.optBoolean("test_key", false));
    }

    /**
     * Downloads the file into dir and checks its SHA-256. A file that is already there with the right checksum is used
     * as it is. Other files in dir are deleted first. Returns the finished file.
     */
    File download(Found f, File dir, Progress progress) throws IOException {
        if (!dir.isDirectory() && !dir.mkdirs()) throw new IOException("Could not make the update folder.");
        File dest = new File(dir, f.name);
        File part = new File(dir, f.name + ".part");
        File[] old = dir.listFiles();
        if (old != null) {
            for (File o : old) {
                if (!o.equals(dest)) //noinspection ResultOfMethodCallIgnored
                    o.delete();
            }
        }
        if (dest.isFile()) {
            if (f.sha256.equals(sha256(dest))) {
                if (progress != null) progress.percent(100);
                return dest;
            }
            //noinspection ResultOfMethodCallIgnored
            dest.delete();
        }

        HttpURLConnection c = open(f.url, 30000);
        MessageDigest md = digest();
        long done = 0;
        try {
            int code = c.getResponseCode();
            if (code == 404) throw new IOException("The update file is not on GitHub (404).");
            if (code != 200) throw new IOException("GitHub answered " + code + " for the update file.");
            long total = c.getContentLengthLong();
            if (total <= 0) total = f.size;
            if (total > MAX_APK) throw new IOException("The update file is too big.");
            int last = -5;
            byte[] buf = new byte[64 * 1024];
            try (InputStream in = c.getInputStream(); OutputStream out = new FileOutputStream(part)) {
                int n;
                while ((n = in.read(buf)) > 0) {
                    done += n;
                    if (done > MAX_APK) throw new IOException("The update file is too big.");
                    md.update(buf, 0, n);
                    out.write(buf, 0, n);
                    if (total > 0 && progress != null) {
                        int pct = (int) Math.min(100, done * 100 / total);
                        if (pct >= last + 5) {
                            last = pct;
                            progress.percent(pct);
                        }
                    }
                }
            }
        } catch (IOException e) {
            //noinspection ResultOfMethodCallIgnored
            part.delete();
            throw e;
        } finally {
            c.disconnect();
        }
        if (done == 0) {
            //noinspection ResultOfMethodCallIgnored
            part.delete();
            throw new IOException("The update file was empty.");
        }
        if (!hex(md.digest()).equals(f.sha256)) {
            //noinspection ResultOfMethodCallIgnored
            part.delete();
            throw new IOException("The downloaded file does not match its checksum, so it was thrown away. Try again.");
        }
        if (!part.renameTo(dest)) {
            //noinspection ResultOfMethodCallIgnored
            part.delete();
            throw new IOException("Could not save the update file.");
        }
        return dest;
    }

    /** Deletes everything in the update folder. */
    static void clean(File dir) {
        File[] files = dir.listFiles();
        if (files == null) return;
        for (File f : files) //noinspection ResultOfMethodCallIgnored
            f.delete();
    }

    // ------------------------------------------------------------ helpers

    private static HttpURLConnection open(String url, int readMs) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setConnectTimeout(15000);
        c.setReadTimeout(readMs);
        c.setInstanceFollowRedirects(true); // GitHub sends release files on to its storage host
        c.setRequestProperty("User-Agent", "RM-Browser-Android");
        c.setRequestProperty("Accept", "*/*");
        return c;
    }

    private static byte[] readSmall(String url) throws IOException {
        HttpURLConnection c = open(url, 30000);
        try {
            int code = c.getResponseCode();
            if (code == 404) {
                throw new IOException("No published build was found. If the GitHub repository is private, the app cannot read it.");
            }
            if (code != 200) throw new IOException("GitHub answered " + code + " for the update list.");
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            try (InputStream in = c.getInputStream()) {
                int n;
                while ((n = in.read(buf)) > 0) {
                    out.write(buf, 0, n);
                    if (out.size() > MAX_JSON) throw new IOException("The update list is too big.");
                }
            }
            return out.toByteArray();
        } finally {
            c.disconnect();
        }
    }

    static String sha256(File f) throws IOException {
        MessageDigest md = digest();
        byte[] buf = new byte[64 * 1024];
        try (InputStream in = new FileInputStream(f)) {
            int n;
            while ((n = in.read(buf)) > 0) md.update(buf, 0, n);
        }
        return hex(md.digest());
    }

    private static MessageDigest digest() throws IOException {
        try {
            return MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new IOException("SHA-256 is not available.");
        }
    }

    static String hex(byte[] b) {
        StringBuilder s = new StringBuilder();
        for (byte x : b) s.append(String.format(Locale.ROOT, "%02x", x & 0xff));
        return s.toString();
    }

    /** Words for a problem, without Java's class names. */
    static String friendly(Exception e) {
        if (e instanceof java.net.UnknownHostException || e instanceof java.net.ConnectException
                || e instanceof java.net.SocketTimeoutException || e instanceof java.net.NoRouteToHostException) {
            return "Could not reach GitHub. Check your internet connection.";
        }
        String m = e.getMessage();
        return m == null || m.isEmpty() ? "Something went wrong while updating." : m;
    }
}
