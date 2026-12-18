package app.rmbrowser;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;

/**
 * The saved passwords and addresses of this phone. They live in one file (vault.bin in the app's private folder),
 * encrypted with AES-256-GCM. The key lives in the Android Keystore and never leaves it, so the file is useless on its own.
 * The file never leaves the phone and is not part of a backup. It is the Java twin of src/vault.rs.
 */
final class Vault {
    /** Something the person can be told: what failed, in a sentence. */
    static final class Problem extends Exception {
        Problem(String message) {
            super(message);
        }
    }

    /** Encrypts and decrypts with a key that is kept apart from the file (the Android Keystore on a phone). */
    interface Aead {
        /** Is there a key already? Looking does not make one. */
        boolean hasKey() throws Problem;

        /** Makes a key when there is none. A key that is there is never replaced. */
        void makeKey() throws Problem;

        /** The sealed form: a 12 byte iv, then the cipher text with its 16 byte tag. */
        byte[] seal(byte[] plain) throws Problem;

        byte[] open(byte[] sealed) throws Problem;
    }

    static final int MAX_LOGINS = 5000;
    static final int MAX_ADDRESSES = 50;
    static final int MAX_NEVER = 1000;

    private final File file;
    private final Aead aead;
    final VaultData data;

    private Vault(File file, Aead aead, VaultData data) {
        this.file = file;
        this.aead = aead;
        this.data = data;
    }

    /** Is there a file of saved passwords yet? (Looking does not touch the keystore.) */
    static boolean exists(File file) {
        return file.isFile();
    }

    /** Deletes the file of saved passwords (the key stays, and is used again by the next file). */
    static void reset(File file) throws Problem {
        if (file.exists() && !file.delete()) throw new Problem("The saved passwords file could not be deleted.");
    }

    private static byte[] readAll(File f) throws IOException {
        try (InputStream in = new FileInputStream(f)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            return out.toByteArray();
        }
    }

    /** Opens the file (it needs the key), or starts an empty one when there is no file yet. */
    static Vault open(File file, Aead aead) throws Problem {
        if (file.isFile()) {
            byte[] bytes;
            try {
                bytes = readAll(file);
            } catch (IOException e) {
                throw new Problem("The saved passwords file could not be read.");
            }
            if (!aead.hasKey()) {
                throw new Problem("The key for the saved passwords is not in the Android Keystore, so the file cannot be opened.");
            }
            byte[] sealed = PasswordRules.unframe(bytes);
            if (sealed == null) throw new Problem("The saved passwords file is not in a format this version knows.");
            byte[] plain = aead.open(sealed);
            VaultData d = VaultData.fromJson(new String(plain, StandardCharsets.UTF_8));
            if (d == null) throw new Problem("The saved passwords file is damaged.");
            return new Vault(file, aead, d);
        }
        // No file yet. A key that is there is kept: it is the one the next file is sealed with.
        if (!aead.hasKey()) aead.makeKey();
        return new Vault(file, aead, new VaultData());
    }

    /** Writes the file: a new copy next to it first, then it takes the place of the old one. */
    void save() throws Problem {
        byte[] plain = data.toJson().getBytes(StandardCharsets.UTF_8);
        byte[] bytes = PasswordRules.frame(aead.seal(plain));
        File dir = file.getParentFile();
        if (dir != null && !dir.isDirectory() && !dir.mkdirs()) throw new Problem("The folder for the saved passwords could not be made.");
        File tmp = new File(dir, file.getName() + ".tmp");
        try {
            try (FileOutputStream out = new FileOutputStream(tmp)) {
                out.write(bytes);
            }
            if (!tmp.renameTo(file)) {
                //noinspection ResultOfMethodCallIgnored
                file.delete();
                if (!tmp.renameTo(file)) throw new IOException("rename");
            }
        } catch (IOException e) {
            //noinspection ResultOfMethodCallIgnored
            tmp.delete();
            throw new Problem("The saved passwords could not be written.");
        }
    }

    private int next() {
        return ++data.nextId;
    }

    VaultData.Login login(int id) {
        return data.login(id);
    }

    /** Saves a login (the values are already cleaned). The same site and user name keeps one entry: its password is replaced. */
    int addLogin(String origin, String user, String pass, String time) throws Problem {
        for (VaultData.Login l : data.logins) {
            if (l.origin.equals(origin) && l.username.equals(user)) {
                l.password = pass;
                l.time = time;
                save();
                return l.id;
            }
        }
        if (data.logins.size() >= MAX_LOGINS) throw new Problem("There are too many saved passwords.");
        VaultData.Login l = new VaultData.Login();
        l.id = next();
        l.origin = origin;
        l.username = user;
        l.password = pass;
        l.time = time;
        data.logins.add(l);
        save();
        return l.id;
    }

    /** Changes the user name and/or the password (null keeps it) of a saved login. */
    void editLogin(int id, String user, String pass, String time) throws Problem {
        VaultData.Login me = data.login(id);
        if (me == null) throw new Problem("That password is not saved any more.");
        for (VaultData.Login l : data.logins) {
            if (l.id != id && l.origin.equals(me.origin) && l.username.equals(user)) {
                throw new Problem("A password for that user name is already saved for this site.");
            }
        }
        me.username = user;
        if (pass != null) me.password = pass;
        me.time = time;
        save();
    }

    void deleteLogin(int id) throws Problem {
        VaultData.Login l = data.login(id);
        if (l != null) data.logins.remove(l);
        save();
    }

    void addNever(String origin) throws Problem {
        if (!data.never.contains(origin)) {
            if (data.never.size() >= MAX_NEVER) throw new Problem("The list of sites that never save is full.");
            data.never.add(origin);
        }
        save();
    }

    void removeNever(String origin) throws Problem {
        data.never.remove(origin);
        save();
    }

    /** Adds an address (id 0) or replaces the one with that id. */
    void saveAddress(int id, VaultData.Address given) throws Problem {
        VaultData.Address a = given.cleaned();
        if (a.isEmpty()) throw new Problem("Fill in at least one part of the address.");
        if (id != 0) {
            int i = -1;
            for (int k = 0; k < data.addresses.size(); k++) if (data.addresses.get(k).id == id) i = k;
            if (i < 0) throw new Problem("That address is not saved any more.");
            a.id = id;
            data.addresses.set(i, a);
        } else {
            if (data.addresses.size() >= MAX_ADDRESSES) throw new Problem("There are too many saved addresses.");
            a.id = next();
            data.addresses.add(a);
        }
        save();
    }

    void deleteAddress(int id) throws Problem {
        VaultData.Address a = data.address(id);
        if (a != null) data.addresses.remove(a);
        save();
    }
}
