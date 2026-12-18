package app.rmbrowser;

import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;

import java.security.GeneralSecurityException;
import java.security.Key;
import java.security.KeyStore;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * The key of the saved passwords: an AES-256 key made inside the Android Keystore. The app can use it to encrypt and
 * decrypt but cannot read it out, and it is not part of any backup. Same recipe as {@link KeystoreTokens}.
 */
final class KeystoreAead implements Vault.Aead {
    private static final String ALIAS = "rm-browser-vault";
    private static final String PROVIDER = "AndroidKeyStore";

    private static SecretKey key() throws GeneralSecurityException, java.io.IOException {
        KeyStore ks = KeyStore.getInstance(PROVIDER);
        ks.load(null);
        Key k = ks.getKey(ALIAS, null);
        return k instanceof SecretKey ? (SecretKey) k : null;
    }

    @Override
    public boolean hasKey() throws Vault.Problem {
        try {
            return key() != null;
        } catch (GeneralSecurityException | java.io.IOException | RuntimeException e) {
            throw new Vault.Problem("The Android Keystore did not answer.");
        }
    }

    @Override
    public void makeKey() throws Vault.Problem {
        try {
            if (key() != null) return;
            KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER);
            g.init(new KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .build());
            g.generateKey();
            if (key() == null) throw new Vault.Problem("The Android Keystore did not keep the key, so nothing can be saved safely.");
        } catch (GeneralSecurityException | java.io.IOException | RuntimeException e) {
            throw new Vault.Problem("The Android Keystore would not make a key, so nothing can be saved safely.");
        }
    }

    @Override
    public byte[] seal(byte[] plain) throws Vault.Problem {
        try {
            SecretKey k = key();
            if (k == null) throw new Vault.Problem("The key for the saved passwords is not in the Android Keystore.");
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.ENCRYPT_MODE, k);
            byte[] iv = c.getIV();
            byte[] ct = c.doFinal(plain);
            byte[] out = new byte[iv.length + ct.length];
            System.arraycopy(iv, 0, out, 0, iv.length);
            System.arraycopy(ct, 0, out, iv.length, ct.length);
            return out;
        } catch (GeneralSecurityException | java.io.IOException | RuntimeException e) {
            throw new Vault.Problem("Could not encrypt the data.");
        }
    }

    @Override
    public byte[] open(byte[] sealed) throws Vault.Problem {
        try {
            SecretKey k = key();
            if (k == null) throw new Vault.Problem("The key for the saved passwords is not in the Android Keystore.");
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.DECRYPT_MODE, k, new GCMParameterSpec(128, sealed, 0, PasswordRules.IV_LEN));
            return c.doFinal(sealed, PasswordRules.IV_LEN, sealed.length - PasswordRules.IV_LEN);
        } catch (GeneralSecurityException | java.io.IOException | RuntimeException e) {
            throw new Vault.Problem("The saved passwords could not be opened: the key in the Android Keystore does not fit the file.");
        }
    }
}
