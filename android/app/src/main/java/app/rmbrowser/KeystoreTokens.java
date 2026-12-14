package app.rmbrowser;

import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.Key;
import java.security.KeyStore;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * Keeps the OneDrive sign-in token on this phone, encrypted with a key that lives in the Android Keystore (the key never
 * leaves the phone's secure storage). The file holds nothing readable without it. If the phone cannot encrypt, nothing is
 * saved: the token is never written as plain text.
 */
final class KeystoreTokens implements OneDrive.Tokens {
    private static final String ALIAS = "rm-browser-onedrive";
    private static final String PROVIDER = "AndroidKeyStore";

    private final File file;

    KeystoreTokens(File dir) {
        file = new File(dir, "onedrive.token");
    }

    private static SecretKey key(boolean create) throws GeneralSecurityException, IOException {
        KeyStore ks = KeyStore.getInstance(PROVIDER);
        ks.load(null);
        Key k = ks.getKey(ALIAS, null);
        if (k instanceof SecretKey) return (SecretKey) k;
        if (!create) return null;
        KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER);
        g.init(new KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return g.generateKey();
    }

    @Override
    public synchronized void save(String token) throws IOException {
        try {
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.ENCRYPT_MODE, key(true));
            byte[] iv = c.getIV();
            byte[] ct = c.doFinal(token.getBytes(StandardCharsets.UTF_8));
            // the file: one byte for the length of the iv, the iv, then the encrypted token
            byte[] out = new byte[1 + iv.length + ct.length];
            out[0] = (byte) iv.length;
            System.arraycopy(iv, 0, out, 1, iv.length);
            System.arraycopy(ct, 0, out, 1 + iv.length, ct.length);
            File tmp = new File(file.getParentFile(), "onedrive.token.tmp");
            try (FileOutputStream o = new FileOutputStream(tmp)) {
                o.write(out);
            }
            if (!tmp.renameTo(file)) {
                //noinspection ResultOfMethodCallIgnored
                file.delete();
                if (!tmp.renameTo(file)) throw new IOException("Could not save the sign-in on this phone.");
            }
        } catch (GeneralSecurityException | RuntimeException e) {
            throw new IOException("This phone could not keep the sign-in safe, so nothing was saved.");
        }
    }

    @Override
    public synchronized String load() {
        if (!file.isFile()) return null;
        try (InputStream in = new FileInputStream(file)) {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            byte[] buf = new byte[1024];
            int n;
            while ((n = in.read(buf)) > 0) b.write(buf, 0, n);
            byte[] all = b.toByteArray();
            int ivLen = all.length > 0 ? all[0] & 0xff : 0;
            if (ivLen < 12 || all.length <= 1 + ivLen) return null;
            SecretKey k = key(false);
            if (k == null) return null;
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.DECRYPT_MODE, k, new GCMParameterSpec(128, all, 1, ivLen));
            byte[] plain = c.doFinal(all, 1 + ivLen, all.length - 1 - ivLen);
            return new String(plain, StandardCharsets.UTF_8);
        } catch (IOException | GeneralSecurityException | RuntimeException e) {
            return null; // unreadable: the person is asked to connect again
        }
    }

    @Override
    public synchronized void forget() {
        //noinspection ResultOfMethodCallIgnored
        file.delete();
        try {
            KeyStore ks = KeyStore.getInstance(PROVIDER);
            ks.load(null);
            if (ks.containsAlias(ALIAS)) ks.deleteEntry(ALIAS);
        } catch (IOException | GeneralSecurityException | RuntimeException e) {
            // the file is gone, which is what matters
        }
    }
}
