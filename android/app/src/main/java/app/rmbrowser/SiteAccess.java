package app.rmbrowser;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.GeolocationPermissions;
import android.webkit.PermissionRequest;
import android.widget.CheckBox;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.List;

/**
 * A page asks to use the phone's location, camera or microphone.
 *
 * The answer comes from the person's choices (SitePerms): a site that was allowed or blocked before gets that answer without
 * a question, and any other site is asked. A page on an address that is not https is refused without a question, and so is
 * a page in a tab that is not in front. When the person allows, Android may still need its own permission for the app; it
 * asks for it here, and the page gets its answer after that.
 *
 * One question is on screen at a time. A second request that comes while it is shown is refused.
 */
final class SiteAccess {
    static final int REQUEST_CODE = 72;

    private final Activity act;
    private final Store store;
    private Pending pending;

    private final class Pending {
        final String site;
        final boolean priv;
        final boolean[] want = new boolean[SitePerms.COUNT];
        /** What the person must say yes or no to: the wanted things that have no saved choice. */
        final boolean[] asking = new boolean[SitePerms.COUNT];
        String geoOrigin;
        GeolocationPermissions.Callback geo;
        PermissionRequest web;
        AlertDialog dialog;

        Pending(String site, boolean priv) {
            this.site = site;
            this.priv = priv;
        }
    }

    SiteAccess(Activity act, Store store) {
        this.act = act;
        this.store = store;
    }

    // ------------------------------------------------------------ what the web view calls

    /** A page wants to know where the phone is. pageUrl is the address of the page in the tab. */
    void location(boolean visible, boolean priv, String pageUrl, String origin, GeolocationPermissions.Callback cb) {
        boolean[] want = new boolean[SitePerms.COUNT];
        want[SitePerms.LOCATION] = true;
        Pending p = begin(visible, priv, pageUrl, want);
        if (p == null) {
            cb.invoke(origin, false, false);
            return;
        }
        p.geo = cb;
        p.geoOrigin = origin;
        route(p);
    }

    /** A page wants the camera or the microphone. Anything else a page may ask for (protected media, MIDI) is refused. */
    void web(boolean visible, boolean priv, String pageUrl, PermissionRequest req) {
        boolean[] want = new boolean[SitePerms.COUNT];
        for (String r : req.getResources()) {
            if (PermissionRequest.RESOURCE_VIDEO_CAPTURE.equals(r)) want[SitePerms.CAMERA] = true;
            else if (PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(r)) want[SitePerms.MICROPHONE] = true;
        }
        if (!want[SitePerms.CAMERA] && !want[SitePerms.MICROPHONE]) {
            req.deny();
            return;
        }
        Pending p = begin(visible, priv, pageUrl, want);
        if (p == null) {
            req.deny();
            return;
        }
        p.web = req;
        route(p);
    }

    /** The web view took a request back (the page moved on), so its question is no longer needed. */
    void canceled(PermissionRequest req) {
        if (pending != null && pending.web == req) drop();
    }

    void geoHidden() {
        if (pending != null && pending.geo != null) drop();
    }

    /** Android's answer to the permission question that route() started. */
    void onResult(int requestCode) {
        Pending p = pending;
        if (p == null || requestCode != REQUEST_CODE) return;
        if (missing(p).isEmpty()) {
            grant(p);
        } else {
            Toast.makeText(act, "Allow this in your phone's settings: Apps, RM Browser, Permissions.", Toast.LENGTH_LONG).show();
            deny(p);
        }
    }

    // ------------------------------------------------------------ the rules

    /** Starts a request, or returns null when it is to be refused at once. */
    private Pending begin(boolean visible, boolean priv, String pageUrl, boolean[] want) {
        if (!visible || pending != null) return null;
        Uri u = Uri.parse(pageUrl == null ? "" : pageUrl);
        if (!SitePerms.secure(u.getScheme())) return null;
        String site = SitePerms.cleanSite(u.getHost());
        if (site == null) return null;
        Pending p = new Pending(site, priv);
        System.arraycopy(want, 0, p.want, 0, SitePerms.COUNT);
        return p;
    }

    private void route(Pending p) {
        SitePerms table = SitePerms.fromJson(store.settings().optJSONObject("site_perms"));
        List<Integer> choices = new ArrayList<>();
        for (int i = 0; i < SitePerms.COUNT; i++) {
            if (!p.want[i]) continue;
            boolean blocked = "block".equals(store.setting(SitePerms.defaultKey(i)));
            int d = SitePerms.decide(table.get(p.site, i), blocked);
            choices.add(d);
            p.asking[i] = d == SitePerms.ASK;
        }
        int[] all = new int[choices.size()];
        for (int i = 0; i < all.length; i++) all[i] = choices.get(i);
        int verdict = SitePerms.decideAll(all);
        if (verdict == SitePerms.BLOCK) {
            deny(p);
        } else if (verdict == SitePerms.ALLOW) {
            proceed(p);
        } else {
            pending = p;
            ask(p);
        }
    }

    /** What the question says: the site and what it wants. Only the things the person has not decided yet. */
    static String question(String site, boolean[] asking) {
        return site + " wants to " + SitePerms.wants(asking) + ".";
    }

    private void ask(final Pending p) {
        pending = p;
        LinearLayout box = new LinearLayout(act);
        box.setOrientation(LinearLayout.VERTICAL);
        int pad = (int) (24 * act.getResources().getDisplayMetrics().density);
        box.setPadding(pad, pad / 3, pad, 0);
        TextView msg = new TextView(act);
        msg.setTextSize(16);
        msg.setText(question(p.site, p.asking));
        box.addView(msg, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        final CheckBox remember = new CheckBox(act);
        remember.setText("Remember my choice for this site");
        remember.setChecked(true);
        // A private tab keeps nothing.
        remember.setVisibility(p.priv ? View.GONE : View.VISIBLE);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        rlp.topMargin = pad / 2;
        box.addView(remember, rlp);

        p.dialog = new AlertDialog.Builder(act)
                .setTitle("Allow this site?")
                .setView(box)
                .setPositiveButton("Allow", (d, w) -> {
                    if (pending != p) return;
                    if (!p.priv && remember.isChecked()) save(p, SitePerms.ALLOW);
                    proceed(p);
                })
                .setNegativeButton("Block", (d, w) -> {
                    if (pending != p) return;
                    if (!p.priv && remember.isChecked()) save(p, SitePerms.BLOCK);
                    deny(p);
                })
                .setOnCancelListener(d -> {
                    if (pending == p) deny(p); // dismissed: no, and nothing is remembered
                })
                .create();
        p.dialog.show();
    }

    /** Remembers the answer for the permissions the person was asked about. */
    private void save(Pending p, int value) {
        SitePerms table = SitePerms.fromJson(store.settings().optJSONObject("site_perms"));
        for (int i = 0; i < SitePerms.COUNT; i++) {
            if (p.asking[i]) table.set(p.site, i, value);
        }
        Store.put(store.settings(), "site_perms", table.toJson());
        store.save();
    }

    // ------------------------------------------------------------ the phone's own permissions

    /** The Android permissions the app still lacks for what the page wants. */
    private List<String> missing(Pending p) {
        List<String> out = new ArrayList<>();
        if (p.want[SitePerms.LOCATION] && !has(Manifest.permission.ACCESS_FINE_LOCATION) && !has(Manifest.permission.ACCESS_COARSE_LOCATION)) {
            out.add(Manifest.permission.ACCESS_FINE_LOCATION);
            out.add(Manifest.permission.ACCESS_COARSE_LOCATION);
        }
        if (p.want[SitePerms.CAMERA] && !has(Manifest.permission.CAMERA)) out.add(Manifest.permission.CAMERA);
        if (p.want[SitePerms.MICROPHONE] && !has(Manifest.permission.RECORD_AUDIO)) out.add(Manifest.permission.RECORD_AUDIO);
        return out;
    }

    private boolean has(String permission) {
        return act.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED;
    }

    /** The person said yes, or had said yes before: get Android's permission if it is missing, then answer the page. */
    private void proceed(Pending p) {
        pending = p;
        List<String> need = missing(p);
        if (need.isEmpty()) {
            grant(p);
            return;
        }
        try {
            act.requestPermissions(need.toArray(new String[0]), REQUEST_CODE);
        } catch (RuntimeException e) {
            deny(p);
        }
    }

    // ------------------------------------------------------------ the answer

    private void grant(Pending p) {
        pending = null;
        if (p.geo != null) {
            p.geo.invoke(p.geoOrigin, true, false);
        } else if (p.web != null) {
            List<String> resources = new ArrayList<>();
            if (p.want[SitePerms.CAMERA]) resources.add(PermissionRequest.RESOURCE_VIDEO_CAPTURE);
            if (p.want[SitePerms.MICROPHONE]) resources.add(PermissionRequest.RESOURCE_AUDIO_CAPTURE);
            p.web.grant(resources.toArray(new String[0]));
        }
    }

    private void deny(Pending p) {
        if (pending == p) pending = null;
        closeDialog(p);
        if (p.geo != null) p.geo.invoke(p.geoOrigin, false, false);
        else if (p.web != null) p.web.deny();
    }

    /** The page no longer waits for an answer: take the question away without answering. */
    private void drop() {
        Pending p = pending;
        pending = null;
        if (p != null) closeDialog(p);
    }

    private void closeDialog(Pending p) {
        if (p.dialog != null) {
            try {
                p.dialog.dismiss();
            } catch (RuntimeException ignored) {
                // the window is already gone
            }
            p.dialog = null;
        }
    }
}
