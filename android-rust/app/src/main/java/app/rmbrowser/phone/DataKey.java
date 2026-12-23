package app.rmbrowser.phone;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;

import java.security.Key;
import java.security.KeyStore;
import java.security.SecureRandom;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * The key of the saved passwords: 32 random bytes, kept on the phone only encrypted by a key that lives in the Android
 * Keystore and cannot be read out of it. The Rust program gets the 32 bytes when it starts and keeps them in memory.
 */
final class DataKey {
    private static final String ALIAS = "rm-browser-vault";
    private static final String PROVIDER = "AndroidKeyStore";
    private static final String PREFS = "rm-browser-key";
    private static final String NAME = "data-key";
    private static final int IV_LEN = 12;

    private DataKey() {}

    /** The key as 64 hex digits, or null when the Keystore cannot give it. A kept key is never replaced. */
    static String hex(Context context) {
        try {
            SharedPreferences prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
            String kept = prefs.getString(NAME, null);
            byte[] key;
            if (kept == null) {
                key = new byte[32];
                new SecureRandom().nextBytes(key);
                String sealed = seal(key);
                // only used when it really was kept and opens again: a file made with a lost key cannot be opened
                if (!prefs.edit().putString(NAME, sealed).commit()) return null;
                if (!java.util.Arrays.equals(key, open(sealed))) return null;
            } else {
                key = open(kept);
            }
            if (key == null || key.length != 32) return null;
            StringBuilder out = new StringBuilder(64);
            for (byte b : key) out.append(Character.forDigit((b >> 4) & 15, 16)).append(Character.forDigit(b & 15, 16));
            return out.toString();
        } catch (Exception e) {
            return null;
        }
    }

    private static SecretKey wrapper(boolean make) throws Exception {
        KeyStore ks = KeyStore.getInstance(PROVIDER);
        ks.load(null);
        Key k = ks.getKey(ALIAS, null);
        if (k instanceof SecretKey) return (SecretKey) k;
        if (!make) return null;
        KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER);
        g.init(new KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return g.generateKey();
    }

    private static String seal(byte[] plain) throws Exception {
        Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
        c.init(Cipher.ENCRYPT_MODE, wrapper(true));
        byte[] iv = c.getIV();
        byte[] ct = c.doFinal(plain);
        byte[] out = new byte[iv.length + ct.length];
        System.arraycopy(iv, 0, out, 0, iv.length);
        System.arraycopy(ct, 0, out, iv.length, ct.length);
        return Base64.encodeToString(out, Base64.NO_WRAP);
    }

    private static byte[] open(String sealed) throws Exception {
        SecretKey k = wrapper(false);
        if (k == null) return null;
        byte[] all = Base64.decode(sealed, Base64.NO_WRAP);
        Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
        c.init(Cipher.DECRYPT_MODE, k, new GCMParameterSpec(128, all, 0, IV_LEN));
        return c.doFinal(all, IV_LEN, all.length - IV_LEN);
    }
}
