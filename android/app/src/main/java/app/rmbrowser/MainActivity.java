package app.rmbrowser;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.DownloadManager;
import android.app.role.RoleManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.Icon;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.Settings;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.text.TextUtils;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.webkit.CookieManager;
import android.webkit.GeolocationPermissions;
import android.webkit.PermissionRequest;
import android.webkit.URLUtil;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageButton;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import androidx.webkit.JavaScriptReplyProxy;
import androidx.webkit.ProxyConfig;
import androidx.webkit.ProxyController;
import androidx.webkit.ScriptHandler;
import androidx.webkit.WebMessageCompat;
import androidx.webkit.WebViewCompat;
import androidx.webkit.WebViewFeature;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * RM Browser for Android: one window, one web view per tab, an address bar, a tab list and a menu.
 * The pages the browser draws itself (new tab, settings, history, bookmarks) are ui/pages.html, the same
 * file the desktop program uses. They talk to this class through window.ipc, just like on the desktop.
 */
public class MainActivity extends Activity {
    private static final int REQ_FILE = 71;
    private static final int REQ_DEFAULT = 72;
    private static final int MAX_TABS = 40;
    private static final int MATCH = ViewGroup.LayoutParams.MATCH_PARENT;
    private static final int WRAP = ViewGroup.LayoutParams.WRAP_CONTENT;

    /** A tab group: a name and a colour. The tabs in it point to it by number. */
    private static final class Group {
        final int id;
        String name;
        int color; // an index into TabGroups.COLORS
        /** Hidden in the tab list. Not saved. */
        boolean collapsed;

        Group(int id, String name, int color) {
            this.id = id;
            this.name = name;
            this.color = color;
        }
    }

    private static final class Tab {
        final int id;
        /** A private tab: its own cookies and storage, no history, not kept when the app restarts. */
        final boolean priv;
        /** The number of the tab group this tab is in, or 0. */
        int group;
        WebView view; // made when the tab is first shown, so restored tabs do not all load at once
        String url;
        String title = "";
        int progress = 100;
        boolean loading;
        /** The site of the page this tab is loading. Read on background threads, so it is volatile. */
        volatile String pageHost;
        /** How many requests the add-ons blocked on the current page. */
        final AtomicInteger blocked = new AtomicInteger();
        /** An add-on setting changed after this page loaded: it loads again the next time the tab is used. */
        boolean stale;
        /** "Desktop site" is on for this tab: sites get a desktop browser's user agent. Not saved. */
        boolean desktop;
        /** The page is shown in Reading mode. */
        boolean reading;
        /** Translates this tab's page. Made the first time it is needed. */
        PageTranslator tr;
        /** The script that runs at the start of every page of this tab (see WebScript). */
        ScriptHandler webScript;
        /** A small picture of the page for its card in the tab switcher. In memory only, never saved. */
        Bitmap thumb;

        Tab(int id, String url, boolean priv) {
            this.id = id;
            this.url = url;
            this.priv = priv;
        }

        Tab(int id, String url) {
            this(id, url, false);
        }
    }

    /** The add-on settings as the background threads that answer requests see them. Replaced whole, never changed. */
    private static final class AddonCfg {
        final boolean ads;
        final boolean trk;
        final boolean pop;
        final boolean cookies;
        final boolean dark;
        final String[] off;

        AddonCfg(boolean ads, boolean trk, boolean pop, boolean cookies, boolean dark, String[] off) {
            this.ads = ads;
            this.trk = trk;
            this.pop = pop;
            this.cookies = cookies;
            this.dark = dark;
            this.off = off;
        }
    }

    private Store store;
    private Backup backup;
    /** True while the window is on screen. Messages for the pages (a finished sign-in, a restore) wait for it. */
    private boolean resumed;
    private AppUpdate update;
    private boolean updatePushQueued;
    private final ArrayList<Runnable> deferred = new ArrayList<>();
    private Blocker blocker;
    private String addonScript = "";
    private volatile AddonCfg addons;
    private final ArrayList<Tab> tabs = new ArrayList<>();
    private final ArrayList<Group> groups = new ArrayList<>();
    private int nextGroupId = 1;
    private final PrivateProfile privProfile = new PrivateProfile();
    private Tab active;
    private int nextId = 1;

    private FrameLayout root;
    private LinearLayout column;
    private LinearLayout bar;
    private FrameLayout content;
    private FrameLayout fullscreen;
    private ProgressBar progress;
    private EditText urlBox;
    private SuggestBar suggest; // the list under the address bar
    private boolean inlining; // true while the app itself edits the box, so the typing watcher stays out of it
    private boolean deletedLast; // the last edit only removed text (no completion then, like Chrome)
    private final ExecutorService suggestPool = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "suggest");
        t.setDaemon(true);
        return t;
    });
    private ImageButton homeBtn;
    private ImageButton reloadBtn;
    private ImageButton menuBtn;
    private MenuPopup menu;
    /** Answers a page that asks for the location, camera or microphone. */
    private SiteAccess siteAccess;
    private int insetTop;
    private int insetBottom;
    private TextView tabsBtn;
    /** The tab switcher: a grid of tab cards that covers the window. */
    private TabGrid grid;
    private LinearLayout findBar;
    private EditText findBox;
    private TextView findCount;
    private ImageButton findUp;
    private ImageButton findDown;
    private ImageButton findClose;
    /** Saved passwords and addresses, and what a web page may ask of them. */
    private Autofill autofill;
    private String autofillJs = "";
    private String langJs = "";
    /** The list of saved logins and the offer to translate, at the bottom of the page area. */
    private BottomBars bars;
    /** The language of the page the translate offer is about: {action, page language, target}. */
    private String[] offerNow;
    private Tab offerTab;

    /** The phone's own user agent (what a site sees when Desktop site is off). */
    private String mobileAgent;
    private String readerScript = "";
    private String pageTrScript = "";
    private ExecutorService netPool;
    private final PageTranslate.Fetcher netFetcher = new HttpFetcher();
    private TextToSpeech tts;
    private boolean ttsReady;
    private Runnable ttsAfter;
    /** The tab being read aloud, or null. */
    private Tab listenTab;
    private int ttsRun;
    private String ttsLast = "";

    private int cBg;
    private int cSurface;
    private int cFg;
    private int cMuted;
    private int cAccent;

    private ValueCallback<Uri[]> fileCallback;
    private View customView;
    private WebChromeClient.CustomViewCallback customCallback;

    // ------------------------------------------------------------ start and stop

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        store = new Store(getFilesDir());
        // OneDrive backup. The pages send their backup commands to it (see onIpc).
        backup = new Backup(store, new OneDrive(new KeystoreTokens(getFilesDir())), new Backup.Host() {
            @Override
            public void ui(Runnable r) {
                runOnUiThread(r);
            }

            @Override
            public void toast(Object page, String msg) {
                whenVisible(() -> toastPage((Tab) page, msg));
            }

            @Override
            public void send(Object page, JSONObject msg) {
                whenVisible(() -> MainActivity.this.send((Tab) page, msg));
            }

            @Override
            public void pushAll() {
                whenVisible(() -> MainActivity.this.pushAll());
            }

            @Override
            public void openBrowser(String url) throws Exception {
                openSignIn(url);
            }

            @Override
            public List<String> openTabUrls() {
                ArrayList<String> out = new ArrayList<>();
                for (Tab t : tabs) {
                    if (!t.priv && Pages.isWeb(t.url)) out.add(t.url);
                }
                return out;
            }

            @Override
            public void openTabs(List<String> urls) {
                for (String u : urls) addTab(u, false);
            }

            @Override
            public void settingsRestored() {
                settingsChanged(true);
            }
        });
        // Updating the app: look for a newer build, download it, and hand it to Android's installer when asked.
        update = new AppUpdate(new AppUpdate.Host() {
            @Override
            public void ui(Runnable r) {
                runOnUiThread(r);
            }

            @Override
            public void changed() {
                if (updatePushQueued) return; // many progress steps while away: one push when back
                updatePushQueued = true;
                whenVisible(() -> {
                    updatePushQueued = false;
                    pushAll();
                });
            }

            @Override
            public void toast(String text) {
                MainActivity.this.toast(text);
            }

            @Override
            public long build() {
                return versionCode();
            }

            @Override
            public boolean auto() {
                return store.updates().optBoolean("auto", true);
            }

            @Override
            public boolean metered() {
                return Installer.metered(MainActivity.this);
            }

            @Override
            public long lastCheckMs() {
                return store.updates().optLong("last_check_ms", 0);
            }

            @Override
            public void checked(long ms) {
                Store.put(store.updates(), "last_check_ms", ms);
                Store.put(store.updates(), "last_check", Store.nowHuman());
                store.save();
            }

            @Override
            public File dir() {
                return new File(getFilesDir(), "updates");
            }

            @Override
            public long now() {
                return System.currentTimeMillis();
            }

            @Override
            public String problem(File apk) {
                return Installer.problem(MainActivity.this, apk);
            }

            @Override
            public boolean canInstall() {
                return Installer.canInstall(MainActivity.this);
            }

            @Override
            public void askInstallPermission() {
                Installer.askPermission(MainActivity.this);
            }

            @Override
            public void install(File apk) throws Exception {
                Installer.install(MainActivity.this, apk);
            }

            @Override
            public void ready(String version) {
                if (!resumed) Notifier.updateReady(MainActivity.this, version); // on screen, the message is enough
            }
        }, Updater.forRepo(Installer.repo(this)));
        Notifier.ensureChannels(this);
        PrivateProfile.purgeOld(); // before any web view exists: what private tabs of earlier runs left behind
        blocker = Blocker.load(this);
        addonScript = Blocker.readAsset(this, "addons.js");
        readerScript = Blocker.readAsset(this, "reader.js");
        pageTrScript = Blocker.readAsset(this, "pagetr.js");
        autofillJs = Blocker.readAsset(this, "autofill.js");
        langJs = Blocker.readAsset(this, "lang.js");
        autofill = makeAutofill();
        refreshAddons();
        applyProxy();
        buildUi();
        applyTheme();

        JSONArray urls = store.savedTabs();
        JSONArray gids = store.savedTabGroups();
        restoreGroups(store.savedGroups());
        for (int i = 0; i < urls.length() && tabs.size() < MAX_TABS; i++) {
            String u = urls.optString(i, "");
            if (u.isEmpty()) continue;
            Tab t = new Tab(nextId++, u);
            t.desktop = store.flag("desktop_default");
            int gid = gids.optInt(i, 0);
            if (groupOf(gid) != null) t.group = gid;
            tabs.add(t);
        }
        pruneGroups();
        if (tabs.isEmpty()) {
            Tab first = new Tab(nextId++, Pages.internal("newtab"));
            first.desktop = store.flag("desktop_default");
            tabs.add(first);
        }
        int idx = Math.max(0, Math.min(store.savedActive(), tabs.size() - 1));
        select(tabs.get(idx));

        // A link opened from another app. Skipped when Android re-creates the window, or it would open twice.
        if (saved == null) {
            String link = linkFrom(getIntent());
            if (link != null) addTab(link, true);
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        String link = linkFrom(intent);
        if (link != null) addTab(link, true);
    }

    private static String linkFrom(Intent i) {
        if (i == null || !Intent.ACTION_VIEW.equals(i.getAction())) return null;
        String s = i.getDataString();
        if (s != null && (s.startsWith("http://") || s.startsWith("https://"))) return s;
        return null;
    }

    /** Runs now when the window is on screen, otherwise as soon as it is back. */
    private void whenVisible(Runnable r) {
        if (resumed) r.run();
        else deferred.add(r);
    }

    @Override
    protected void onPause() {
        super.onPause();
        resumed = false;
        closeMenu();
        stopListening(); // the voice stops when the app is left
        if (active != null && active.view != null) active.view.onPause();
        saveSession();
        CookieManager.getInstance().flush();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (active != null && active.view != null) active.view.onResume();
        resumed = true;
        Notifier.clearUpdate(this); // "Update ready" has done its job once the app is open
        if (active != null && active.tr != null) active.tr.resume();
        if (update != null) update.startup(); // looks for a newer build when it is time (about every 6 hours)
        if (!deferred.isEmpty()) {
            ArrayList<Runnable> run = new ArrayList<>(deferred);
            deferred.clear();
            for (Runnable r : run) r.run();
        }
    }

    @Override
    protected void onDestroy() {
        stopListening();
        if (tts != null) {
            tts.shutdown();
            tts = null;
        }
        if (netPool != null) netPool.shutdownNow();
        for (Tab t : tabs) {
            if (t.tr != null) t.tr.stop();
            if (t.view != null) {
                content.removeView(t.view);
                t.view.destroy();
                t.view = null;
            }
        }
        privProfile.end();
        super.onDestroy();
    }

    @Override
    public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        closeMenu();
        applyTheme();
        refreshBar();
    }

    private void saveSession() {
        // Private tabs are never saved: they are gone when the app restarts.
        JSONArray urls = new JSONArray();
        JSONArray gids = new JSONArray();
        int act = 0;
        int kept = 0;
        for (Tab t : tabs) {
            if (t.priv) {
                if (t == active) act = Math.max(0, kept - 1);
                continue;
            }
            if (t == active) act = kept;
            urls.put(t.url);
            gids.put(t.group);
            kept++;
        }
        JSONArray gs = new JSONArray();
        try {
            for (Group g : groups) {
                JSONObject o = new JSONObject();
                o.put("id", g.id);
                o.put("name", g.name);
                o.put("color", g.color);
                gs.put(o);
            }
        } catch (org.json.JSONException ignored) {
            gs = new JSONArray();
        }
        store.saveTabs(urls, act);
        store.saveGroups(gs, gids);
        store.save();
    }

    @Override
    public void onBackPressed() {
        if (customView != null) {
            hideCustomView();
        } else if (grid != null && grid.isShowing()) {
            grid.back(); // leaves "Select tabs" mode first
        } else if (autofill.suggesting()) {
            autofill.dismissSuggestions();
        } else if (findBar.getVisibility() == View.VISIBLE) {
            closeFind();
        } else if (active != null && active.reading) {
            toggleReading(active);
        } else if (urlBox.hasFocus()) {
            urlBox.clearFocus();
            hideKeyboard();
        } else if (active != null && active.view != null && active.view.canGoBack()) {
            active.view.goBack();
        } else if (tabs.size() > 1) {
            closeTab(active);
        } else {
            super.onBackPressed();
        }
    }

    // ------------------------------------------------------------ the window

    private int dp(int v) {
        return (int) TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, getResources().getDisplayMetrics());
    }

    private ImageButton iconButton(int res, String label, View.OnClickListener click) {
        ImageButton b = new ImageButton(this);
        b.setImageResource(res);
        b.setContentDescription(label);
        TypedValue tv = new TypedValue();
        if (getTheme().resolveAttribute(android.R.attr.selectableItemBackgroundBorderless, tv, true)) {
            b.setBackgroundResource(tv.resourceId);
        } else {
            b.setBackgroundColor(Color.TRANSPARENT);
        }
        b.setOnClickListener(click);
        b.setLayoutParams(new LinearLayout.LayoutParams(dp(44), dp(44)));
        return b;
    }

    /** What the list under the address bar needs from the window. */
    private SuggestBar.Host makeSuggestHost() {
        return new SuggestBar.Host() {
            @Override
            public Store store() {
                return store;
            }

            @Override
            public boolean privateTab() {
                return privateUi();
            }

            @Override
            public void go(Suggest.Row row) {
                // a suggested search is a search even when it looks like an address (such as "node.js")
                String url = row.searches() ? Pages.searchUrl(row.go, store) : Pages.resolve(row.go, store);
                urlBox.clearFocus();
                hideKeyboard();
                if (active != null && url != null) load(active, url);
            }

            @Override
            public void fill(String text) {
                inlining = true;
                try {
                    urlBox.setText(text);
                    urlBox.setSelection(urlBox.getText().length());
                } finally {
                    inlining = false;
                }
                suggest.edited(text, false);
            }

            @Override
            public void later(Runnable r, long ms) {
                urlBox.postDelayed(r, ms);
            }

            @Override
            public void background(Runnable r) {
                try {
                    suggestPool.execute(r);
                } catch (RuntimeException e) {
                    // the window is closing
                }
            }

            @Override
            public void ui(Runnable r) {
                runOnUiThread(r);
            }
        };
    }

    private void buildUi() {
        root = new FrameLayout(this);
        column = new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);

        bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setPadding(dp(6), dp(6), dp(6), dp(6));

        homeBtn = iconButton(R.drawable.ic_home, "Home", v -> goHome());

        urlBox = new EditText(this);
        urlBox.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        urlBox.setImeOptions(EditorInfo.IME_ACTION_GO | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        urlBox.setSelectAllOnFocus(true);
        urlBox.setEllipsize(TextUtils.TruncateAt.END);
        urlBox.setGravity(Gravity.CENTER_VERTICAL);
        urlBox.setTextSize(15);
        urlBox.setPadding(dp(16), 0, dp(16), 0);
        urlBox.setOnEditorActionListener((tv, actionId, ev) -> {
            boolean go = actionId == EditorInfo.IME_ACTION_GO
                    || (ev != null && ev.getKeyCode() == KeyEvent.KEYCODE_ENTER && ev.getAction() == KeyEvent.ACTION_DOWN);
            if (!go) return false;
            String url = Pages.resolve(tv.getText().toString(), store);
            urlBox.clearFocus();
            hideKeyboard();
            if (active != null && url != null) load(active, url);
            return true;
        });
        urlBox.setOnFocusChangeListener((v, hasFocus) -> {
            if (!hasFocus) {
                suggest.hide();
                if (active != null) urlBox.setText(Pages.display(active.url));
            } else if (urlBox.hasWindowFocus() && urlBox.isInTouchMode()) {
                // Like Chrome: the box lists the recent searches as soon as it is tapped. (Android may give the box focus by itself when
                // the window opens or after focus is cleared, with nobody touching the screen; nothing is listed then.)
                suggest.showRecent();
            }
        });
        suggest = new SuggestBar(this, makeSuggestHost(), new SuggestFetcher());
        urlBox.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence c, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence c, int start, int before, int count) {
                deletedLast = SuggestBar.deleted(before, count);
            }

            @Override
            public void afterTextChanged(Editable e) {
                if (inlining || !urlBox.hasFocus()) return; // not typed by the person
                String typed = e.toString();
                boolean atEnd = urlBox.getSelectionStart() == typed.length() && urlBox.getSelectionEnd() == typed.length();
                String add = SuggestBar.suffix(typed, suggest.edited(typed, SuggestBar.mayComplete(deletedLast, atEnd)));
                if (add != null) {
                    // Like Chrome: the rest of the site name is added and selected, so the next key replaces it
                    inlining = true;
                    try {
                        e.append(add);
                        urlBox.setSelection(typed.length(), typed.length() + add.length());
                    } finally {
                        inlining = false;
                    }
                }
            }
        });
        LinearLayout.LayoutParams ulp = new LinearLayout.LayoutParams(0, dp(42), 1f);
        ulp.setMargins(dp(4), 0, dp(4), 0);
        urlBox.setLayoutParams(ulp);

        reloadBtn = iconButton(R.drawable.ic_refresh, "Reload", v -> {
            if (active == null || active.view == null) return;
            if (active.loading) active.view.stopLoading();
            else active.view.reload();
        });

        tabsBtn = new TextView(this);
        tabsBtn.setGravity(Gravity.CENTER);
        tabsBtn.setTextSize(13);
        tabsBtn.setTypeface(Typeface.DEFAULT_BOLD);
        tabsBtn.setContentDescription("Tabs");
        tabsBtn.setOnClickListener(v -> showTabs());
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(dp(30), dp(30));
        tlp.setMargins(dp(7), 0, dp(7), 0);
        tabsBtn.setLayoutParams(tlp);

        menuBtn = iconButton(R.drawable.ic_more, "Menu", v -> showMenu());

        bar.addView(homeBtn);
        bar.addView(urlBox);
        bar.addView(reloadBtn);
        bar.addView(tabsBtn);
        bar.addView(menuBtn);

        progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        progress.setMax(100);
        progress.setVisibility(View.INVISIBLE);

        content = new FrameLayout(this);

        // The bar for "Find in page": under the address bar, hidden until asked for.
        findBar = new LinearLayout(this);
        findBar.setOrientation(LinearLayout.HORIZONTAL);
        findBar.setGravity(Gravity.CENTER_VERTICAL);
        findBar.setPadding(dp(6), dp(2), dp(6), dp(6));
        findBar.setVisibility(View.GONE);
        findBox = new EditText(this);
        findBox.setInputType(InputType.TYPE_CLASS_TEXT);
        findBox.setImeOptions(EditorInfo.IME_ACTION_SEARCH | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        findBox.setSingleLine(true);
        findBox.setHint("Find in page");
        findBox.setGravity(Gravity.CENTER_VERTICAL);
        findBox.setTextSize(15);
        findBox.setPadding(dp(16), 0, dp(8), 0);
        findBox.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence c, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence c, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable e) {
                runFind();
            }
        });
        findBox.setOnEditorActionListener((tv, actionId, ev) -> {
            findStep(true);
            hideKeyboard();
            return true;
        });
        LinearLayout.LayoutParams flp = new LinearLayout.LayoutParams(0, dp(42), 1f);
        flp.setMargins(dp(4), 0, dp(4), 0);
        findBox.setLayoutParams(flp);
        findCount = new TextView(this);
        findCount.setTextSize(13);
        findCount.setGravity(Gravity.CENTER);
        findCount.setPadding(dp(4), 0, dp(4), 0);
        findUp = iconButton(R.drawable.ic_arrow_up, "Previous match", v -> findStep(false));
        findDown = iconButton(R.drawable.ic_arrow_down, "Next match", v -> findStep(true));
        findClose = iconButton(R.drawable.ic_close, "Close find", v -> closeFind());
        findBar.addView(findBox);
        findBar.addView(findCount);
        findBar.addView(findUp);
        findBar.addView(findDown);
        findBar.addView(findClose);

        column.addView(bar, new LinearLayout.LayoutParams(MATCH, WRAP));
        column.addView(progress, new LinearLayout.LayoutParams(MATCH, dp(3)));
        column.addView(findBar, new LinearLayout.LayoutParams(MATCH, WRAP));
        FrameLayout stage = new FrameLayout(this);
        stage.addView(content, new FrameLayout.LayoutParams(MATCH, MATCH));
        stage.addView(suggest.view(), new FrameLayout.LayoutParams(MATCH, MATCH)); // over the page while typing in the address bar
        LinearLayout overlay = new LinearLayout(this);
        stage.addView(overlay, new FrameLayout.LayoutParams(MATCH, WRAP, Gravity.BOTTOM));
        bars = new BottomBars(this, overlay);
        column.addView(stage, new LinearLayout.LayoutParams(MATCH, 0, 1f));

        fullscreen = new FrameLayout(this);
        fullscreen.setBackgroundColor(Color.BLACK);
        fullscreen.setVisibility(View.GONE);

        grid = new TabGrid(this, makeGridHost());

        root.addView(column, new FrameLayout.LayoutParams(MATCH, MATCH));
        root.addView(grid.view(), new FrameLayout.LayoutParams(MATCH, MATCH));
        root.addView(fullscreen, new FrameLayout.LayoutParams(MATCH, MATCH));

        // Keep the bar clear of the status bar, the gesture bar and the keyboard.
        root.setOnApplyWindowInsetsListener((v, ins) -> {
            insetTop = ins.getSystemWindowInsetTop();
            insetBottom = ins.getSystemWindowInsetBottom();
            column.setPadding(ins.getSystemWindowInsetLeft(), ins.getSystemWindowInsetTop(),
                    ins.getSystemWindowInsetRight(), ins.getSystemWindowInsetBottom());
            grid.setInsets(ins.getSystemWindowInsetLeft(), ins.getSystemWindowInsetTop(),
                    ins.getSystemWindowInsetRight(), ins.getSystemWindowInsetBottom());
            return ins;
        });
        setContentView(root);
    }

    /** True while a private tab is the one in front. */
    private boolean privateUi() {
        return active != null && active.priv;
    }

    private boolean isDark() {
        String t = store.setting("theme");
        if ("Dark".equals(t)) return true;
        if ("Light".equals(t)) return false;
        int mode = getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        return mode == Configuration.UI_MODE_NIGHT_YES;
    }

    /** {background, surface, ink, muted ink, accent}: the same colours as the pages, so the bar and the page look like one thing. */
    private int[] palette(boolean dark, boolean priv) {
        if (priv) return new int[] {0xFF16151B, 0xFF25242C, 0xFFEDEBF2, 0xFFA9A6B5, 0xFFB9A8FF};
        if (dark) return new int[] {0xFF0F1514, 0xFF1B2221, 0xFFE6EBE9, 0xFF9AA6A2, 0xFF45C2AA};
        return new int[] {0xFFEDF0EE, 0xFFFFFFFF, 0xFF1B1F23, 0xFF58616A, 0xFF0B6E5F};
    }

    /** Same colours as the pages, so the bar and the page look like one thing. */
    private void applyTheme() {
        // A private tab in front: always dark, and a different tint so it is easy to tell.
        int[] pal = palette(isDark(), privateUi());
        cBg = pal[0];
        cSurface = pal[1];
        cFg = pal[2];
        cMuted = pal[3];
        cAccent = pal[4];

        root.setBackgroundColor(cSurface);
        bar.setBackgroundColor(cSurface);

        GradientDrawable field = new GradientDrawable();
        field.setColor(cBg);
        field.setCornerRadius(dp(21));
        urlBox.setBackground(field);
        urlBox.setTextColor(cFg);
        urlBox.setHintTextColor(cMuted);
        suggest.theme(cSurface, cFg, cMuted, cAccent);

        homeBtn.setColorFilter(cFg);
        reloadBtn.setColorFilter(cFg);
        menuBtn.setColorFilter(cFg);

        GradientDrawable box = new GradientDrawable();
        box.setColor(Color.TRANSPARENT);
        box.setCornerRadius(dp(7));
        box.setStroke(dp(2), cFg);
        tabsBtn.setBackground(box);
        tabsBtn.setTextColor(cFg);

        progress.setProgressTintList(ColorStateList.valueOf(cAccent));
        progress.setProgressBackgroundTintList(ColorStateList.valueOf(cBg));

        findBar.setBackgroundColor(cSurface);
        GradientDrawable findField = new GradientDrawable();
        findField.setColor(cBg);
        findField.setCornerRadius(dp(21));
        findBox.setBackground(findField);
        findBox.setTextColor(cFg);
        findBox.setHintTextColor(cMuted);
        findCount.setTextColor(cMuted);
        findUp.setColorFilter(cFg);
        findDown.setColorFilter(cFg);
        findClose.setColorFilter(cFg);

        for (Tab t : tabs) {
            if (t.view != null) t.view.setBackgroundColor(cSurface);
        }

        if (grid != null) grid.restyle();
        applyBars();
    }

    /** Status bar and gesture bar: same colour as the toolbar (or as the tab switcher), with icons that can be read on it. */
    private void applyBars() {
        boolean d = isDark() || privateUi();
        int barColor = cSurface;
        if (grid != null && grid.isShowing()) {
            barColor = palette(isDark(), grid.showingPrivate())[0];
            d = isDark() || grid.showingPrivate();
        }
        if (bars != null) bars.theme(cSurface, cFg, cMuted, cAccent);
        getWindow().setStatusBarColor(barColor);
        getWindow().setNavigationBarColor(barColor);
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = getWindow().getInsetsController();
            if (c != null) { // not there yet while the window is still being made: see onWindowFocusChanged
                int light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                        | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                c.setSystemBarsAppearance(d ? 0 : light, light);
            }
        }
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) applyBars();
    }

    private void refreshBar() {
        if (active == null) return;
        tabsBtn.setText(String.valueOf(tabs.size()));
        if (!urlBox.hasFocus()) {
            urlBox.setText(Pages.display(active.url));
            suggest.hide();
        }
        urlBox.setHint("Search " + store.setting("engine") + " or type a URL");
        homeBtn.setVisibility(store.flag("show_home") ? View.VISIBLE : View.GONE);
        urlBox.setCompoundDrawablesRelativeWithIntrinsicBounds(active.priv ? R.drawable.ic_incognito : 0, 0, 0, 0);
        urlBox.setCompoundDrawablePadding(dp(10));
        urlBox.setCompoundDrawableTintList(ColorStateList.valueOf(cFg));
        reloadBtn.setImageResource(active.loading ? R.drawable.ic_close : R.drawable.ic_refresh);
        reloadBtn.setContentDescription(active.loading ? "Stop" : "Reload");
        refreshProgress();
    }

    private void refreshProgress() {
        boolean show = active != null && active.loading && active.progress < 100;
        progress.setVisibility(show ? View.VISIBLE : View.INVISIBLE);
        if (show) progress.setProgress(active.progress);
    }

    /** Puts the cursor in the address bar, opens the keyboard and lists the recent searches. */
    private void focusAddressBar() {
        if (urlBox == null) return;
        urlBox.requestFocus();
        if (!urlBox.hasFocus()) return;
        suggest.showRecent();
        Runnable keyboard = () -> {
            if (!urlBox.hasFocus()) return;
            InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) imm.showSoftInput(urlBox, 0);
        };
        urlBox.post(keyboard);
        urlBox.postDelayed(keyboard, 150); // the page's own touch handling may still be finishing
    }

    private void hideKeyboard() {
        InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        if (imm != null) imm.hideSoftInputFromWindow(urlBox.getWindowToken(), 0);
    }

    private void toast(String msg) {
        Toast.makeText(this, msg, Toast.LENGTH_SHORT).show();
    }

    private void immersive(boolean on) {
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = getWindow().getInsetsController();
            if (c == null) return;
            if (on) {
                c.hide(WindowInsets.Type.systemBars());
                c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            } else {
                c.show(WindowInsets.Type.systemBars());
            }
        } else {
            int flags = View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_LAYOUT_STABLE;
            getWindow().getDecorView().setSystemUiVisibility(on ? flags : View.SYSTEM_UI_FLAG_VISIBLE);
        }
    }

    private void showCustomView(View v, WebChromeClient.CustomViewCallback cb) {
        if (customView != null) {
            cb.onCustomViewHidden();
            return;
        }
        customView = v;
        customCallback = cb;
        fullscreen.removeAllViews();
        fullscreen.addView(v, new FrameLayout.LayoutParams(MATCH, MATCH));
        fullscreen.setVisibility(View.VISIBLE);
        column.setVisibility(View.GONE);
        immersive(true);
    }

    private void hideCustomView() {
        if (customView == null) return;
        fullscreen.removeAllViews();
        fullscreen.setVisibility(View.GONE);
        column.setVisibility(View.VISIBLE);
        immersive(false);
        customView = null;
        if (customCallback != null) customCallback.onCustomViewHidden();
        customCallback = null;
    }

    // ------------------------------------------------------------ tabs

    private Tab addTab(String url, boolean show) {
        return addTab(url, show, false);
    }

    private Tab addTab(String url, boolean show, boolean priv) {
        if (tabs.size() >= MAX_TABS) {
            toast("Too many tabs open. Close one first.");
            return active;
        }
        Tab t = new Tab(nextId++, url, priv);
        t.desktop = store.flag("desktop_default"); // Settings, Site settings, Desktop site
        tabs.add(t);
        if (show) select(t);
        else refreshBar();
        return t;
    }

    /** A private tab: its own cookies and storage, no history, gone when the app restarts. */
    private void newPrivateTab() {
        if (!PrivateProfile.supported()) {
            toast("Private tabs need a newer Android System WebView. Update it in Google Play.");
            return;
        }
        addTab(Pages.internal("private"), true, true);
    }

    private void select(Tab t) {
        closeFind();
        if (listenTab != null && listenTab != t) stopListening();
        Tab prev = active;
        if (prev != null && prev != t) captureThumb(prev); // its card in the tab switcher
        if (prev != null && prev != t) {
            autofill.pageChanged(prev); // the list of saved logins was about the page that is leaving
            hideOffer();
        }
        if (prev != null && prev != t && prev.view != null) prev.view.onPause();
        active = t;
        boolean fresh = t.view == null;
        if (!ensureView(t)) {
            // A private tab must never fall back to the shared storage, so it is closed instead.
            toast("Private tabs are not available on this phone.");
            closeTab(t);
            return;
        }
        // An add-on setting changed since this page loaded: load it again now that it is shown.
        if (t.stale) {
            t.stale = false;
            if (!fresh && Pages.isWeb(t.url)) t.view.reload();
        }
        content.removeAllViews();
        content.addView(t.view, new FrameLayout.LayoutParams(MATCH, MATCH));
        t.view.onResume();
        if (prev == null || prev.priv != t.priv) applyTheme();
        // A private tab does not show its page in the list of recent apps.
        updateRecents();
        refreshBar();
        if (t.tr != null) t.tr.resume(); // a translation that was going on keeps going
    }

    private void closeTab(Tab t) {
        int i = tabs.indexOf(t);
        if (i < 0) return;
        if (t.tr != null) t.tr.stop();
        if (listenTab == t) stopListening();
        autofill.tabClosed(t);
        if (offerTab == t) hideOffer();
        tabs.remove(i);
        t.thumb = null;
        if (t.view != null) {
            content.removeView(t.view);
            t.view.stopLoading();
            t.view.destroy();
            t.view = null;
        }
        if (t.priv) {
            boolean more = false;
            for (Tab o : tabs) if (o.priv) more = true;
            if (!more) privProfile.end(); // the last private tab: forget the private session
        }
        pruneGroups();
        if (tabs.isEmpty()) {
            active = null;
            addTab(Pages.internal("newtab"), true);
            return;
        }
        if (t == active) {
            active = null;
            select(tabs.get(Math.min(i, tabs.size() - 1)));
        } else {
            refreshBar();
        }
    }

    private void load(Tab t, String url) {
        t.url = url;
        if (t.view == null) ensureView(t); // starts loading t.url
        else t.view.loadUrl(url);
        if (t == active) refreshBar();
    }

    private void goHome() {
        String home = store.setting("home_url").trim();
        String url = home.isEmpty() ? null : Pages.resolve(home, store);
        if (active != null) load(active, url != null ? url : Pages.internal(active.priv ? "private" : "newtab"));
    }

    private void openPage(String route) {
        String url = Pages.internal(route);
        if (active != null && Pages.isInternal(active.url) && Pages.route(active.url).equals("newtab")) load(active, url);
        else addTab(url, true);
    }

    private static String hostOf(String url) {
        try {
            String h = Uri.parse(url).getHost();
            if (h == null) return url;
            return h.startsWith("www.") ? h.substring(4) : h;
        } catch (RuntimeException e) {
            return url;
        }
    }

    private String labelOf(Tab t) {
        if (!t.title.isEmpty()) return t.title;
        String d = Pages.display(t.url);
        if (!d.isEmpty()) return Pages.isInternal(t.url) ? d : hostOf(t.url);
        return t.priv ? "New private tab" : "New tab";
    }

    private View dot(int color, int size) {
        View v = new View(this);
        GradientDrawable g = new GradientDrawable();
        g.setShape(GradientDrawable.OVAL);
        g.setColor(color);
        v.setBackground(g);
        v.setLayoutParams(new LinearLayout.LayoutParams(dp(size), dp(size)));
        return v;
    }

    // ------------------------------------------------------------ tab switcher

    private void showTabs() {
        captureThumb(active);
        hideKeyboard();
        grid.show(active != null && active.priv);
    }

    /** A small picture of the page in front, for its card in the tab switcher. Kept in memory only. */
    private void captureThumb(Tab t) {
        if (t == null || t.view == null || t.view.getVisibility() != View.VISIBLE || t.view.getParent() == null) return;
        try {
            Bitmap b = Thumbs.capture(t.view);
            if (b != null) t.thumb = b;
        } catch (RuntimeException | OutOfMemoryError e) {
            // no picture: the card shows a letter instead
        }
    }

    private Tab tabById(int id) {
        for (Tab t : tabs) if (t.id == id) return t;
        return null;
    }

    private int countTabs(boolean priv) {
        int n = 0;
        for (Tab t : tabs) if (t.priv == priv) n++;
        return n;
    }

    /** A private tab never shows in the list of recent apps, and neither do the pictures of private tabs in the tab switcher. */
    private void updateRecents() {
        if (Build.VERSION.SDK_INT < 33) return;
        boolean hide = (active != null && active.priv) || (grid != null && grid.showingPrivate());
        setRecentsScreenshotEnabled(!hide);
    }

    /** The cards of one pane (Tabs or Private) that match the search, with a heading line before each tab group. */
    private List<TabGrid.Entry> gridEntries(boolean priv, String query) {
        List<TabSwitcher.Tab> all = new ArrayList<>();
        Map<Integer, Tab> byId = new HashMap<>();
        for (Tab t : tabs) {
            String host = Pages.isWeb(t.url) ? hostOf(t.url) : "";
            all.add(new TabSwitcher.Tab(t.id, t.group, t.priv, labelOf(t), host));
            byId.put(t.id, t);
        }
        Set<Integer> collapsed = new HashSet<>();
        for (Group g : groups) if (g.collapsed) collapsed.add(g.id);
        List<TabGrid.Entry> out = new ArrayList<>();
        for (TabSwitcher.Step st : TabSwitcher.plan(all, priv, query, collapsed)) {
            if (st.header) {
                Group g = groupOf(st.id);
                if (g != null) out.add(TabGrid.Entry.header(g.id, TabGroups.COLORS[g.color], groupTitle(g), tabsIn(g), g.collapsed));
                continue;
            }
            Tab t = byId.get(st.id);
            if (t == null) continue;
            Group g = groupOf(t.group);
            String host = Pages.isWeb(t.url) ? hostOf(t.url) : "";
            String label = labelOf(t);
            out.add(TabGrid.Entry.card(t.id, label, host, TabSwitcher.letter(label, host), t.priv, t == active, t.thumb,
                    g != null ? TabGroups.COLORS[g.color] : 0));
        }
        return out;
    }

    private TabGrid.Host makeGridHost() {
        return new TabGrid.Host() {
            @Override
            public List<TabGrid.Entry> entries(boolean priv, String query) {
                return gridEntries(priv, query);
            }

            @Override
            public int count(boolean priv) {
                return countTabs(priv);
            }

            @Override
            public int[] palette(boolean priv) {
                return MainActivity.this.palette(isDark(), priv);
            }

            @Override
            public void open(int tabId) {
                Tab t = tabById(tabId);
                if (t == null) return;
                grid.hide();
                select(t);
            }

            @Override
            public void close(int tabId) {
                Tab t = tabById(tabId);
                if (t != null) closeTab(t);
            }

            @Override
            public void newTab(boolean priv) {
                if (priv) {
                    if (PrivateProfile.supported()) grid.hide();
                    newPrivateTab();
                } else {
                    grid.hide();
                    addTab(Pages.internal("newtab"), true);
                }
            }

            @Override
            public void toggleGroup(int groupId) {
                Group g = groupOf(groupId);
                if (g == null) return;
                g.collapsed = !g.collapsed;
                grid.refresh();
            }

            @Override
            public void groupOptions(int groupId) {
                Group g = groupOf(groupId);
                if (g != null) showGroupActions(g, () -> grid.refresh());
            }

            @Override
            public void more(boolean priv) {
                showGridMenu(priv);
            }

            @Override
            public void selectMore(boolean priv, int selected, int total) {
                showCard(priv, MenuModel.selectionSections(priv, selected, total));
            }

            @Override
            public void mode(boolean showing, boolean priv) {
                applyBars();
                updateRecents();
            }

            @Override
            public void hideKeyboard() {
                MainActivity.this.hideKeyboard();
            }
        };
    }

    /** The three-dot menu of the tab switcher: a card like Chrome's, with rows only. */
    private void showGridMenu(final boolean priv) {
        showCard(priv, MenuModel.gridSections(priv, countTabs(priv)));
    }

    /** Draws rows as a card at the top right, in the colours of the pane the grid shows. */
    private void showCard(final boolean priv, List<List<MenuModel.Row>> rows) {
        if (rows.isEmpty()) return;
        closeMenu();
        int[] p = palette(isDark(), priv);
        int card = TabSwitcher.mix(p[1], p[2], 0.08f); // a little different from the cards behind it
        menu = new MenuPopup(this, root, new MenuPopup.Colors(card, p[0], p[2], p[3], p[4]), id -> onGridMenuPick(id, priv));
        menu.show(new ArrayList<MenuModel.Btn>(), rows, insetTop, insetBottom);
    }

    private void onGridMenuPick(int id, boolean priv) {
        switch (id) {
            case MenuModel.R_NEWTAB:
                grid.hide();
                addTab(Pages.internal("newtab"), true);
                break;
            case MenuModel.R_INCOGNITO:
                if (PrivateProfile.supported()) grid.hide();
                newPrivateTab();
                break;
            case MenuModel.R_NEWGROUP:
                newGroupFromGrid();
                break;
            case MenuModel.R_CLOSEALL:
                confirmCloseAll(priv);
                break;
            case MenuModel.R_SELECT:
                grid.startSelect();
                break;
            case MenuModel.R_DELETE:
                grid.hide();
                openPage("settings#privacy");
                break;
            case MenuModel.R_SETTINGS:
                grid.hide();
                openPage("settings");
                break;
            case MenuModel.R_SEL_ALL:
                grid.selectAll();
                break;
            case MenuModel.R_SEL_NONE:
                grid.clearSelection();
                break;
            case MenuModel.R_SEL_CLOSE:
                closeSelected(priv);
                break;
            case MenuModel.R_SEL_GROUP:
                groupSelected();
                break;
            default:
                break;
        }
    }

    /** "New tab group": a new tab that is put in a new group, and the grid stays up so the group can be seen. */
    private void newGroupFromGrid() {
        if (tabs.size() >= MAX_TABS) {
            toast("Too many tabs open. Close one first.");
            return;
        }
        Tab t = addTab(Pages.internal("newtab"), false);
        grid.refresh();
        showGroupEditor(null, t, () -> grid.refresh());
    }

    private List<Tab> selectedTabs() {
        List<Tab> out = new ArrayList<>();
        for (int id : grid.selectedIds()) {
            Tab t = tabById(id);
            if (t != null) out.add(t);
        }
        return out;
    }

    private void closeSelected(boolean priv) {
        List<Tab> doomed = selectedTabs();
        if (doomed.isEmpty()) return;
        grid.exitSelect();
        closeAll(doomed, priv);
    }

    private void groupSelected() {
        final List<Tab> ts = new ArrayList<>();
        for (Tab t : selectedTabs()) if (!t.priv) ts.add(t); // private tabs are not grouped
        if (ts.isEmpty()) return;
        Runnable done = () -> grid.exitSelect();
        if (groups.isEmpty()) showGroupEditor(null, ts, done);
        else showGroupPicker(ts, done);
    }

    private void confirmCloseAll(final boolean priv) {
        final List<Tab> doomed = new ArrayList<>();
        for (Tab t : tabs) if (t.priv == priv) doomed.add(t);
        if (doomed.isEmpty()) return;
        new AlertDialog.Builder(this)
                .setTitle(TabSwitcher.closeAllTitle(priv))
                .setMessage(TabSwitcher.closeAllDetail(priv, doomed.size()))
                .setPositiveButton("Close all", (d, w) -> closeAll(doomed, priv))
                .setNegativeButton("Cancel", null)
                .show();
    }

    /**
     * Closes tabs of one pane (all of them, or the ticked ones). The tab in front goes last, so the tabs in between are not made
     * just to be shown for a moment. When it goes and the pane still has tabs, one of them comes to the front; when it goes and
     * the pane has none left, a normal pane gets a fresh tab first so the page does not land on a private tab.
     */
    private void closeAll(List<Tab> doomed, boolean priv) {
        Tab front = active;
        boolean frontGoes = front != null && doomed.contains(front);
        for (Tab t : doomed) if (t != front) closeTab(t);
        if (!frontGoes) {
            grid.closed();
            return;
        }
        Tab keep = null;
        for (Tab o : tabs) {
            if (o != front && o.priv == priv) {
                keep = o;
                break;
            }
        }
        if (keep != null) {
            select(keep);
        } else if (!priv) {
            addTab(Pages.internal("newtab"), true);
        }
        closeTab(front);
        if (keep != null) grid.closed();
        else grid.hide();
    }

    // ------------------------------------------------------------ tab groups

    private Group groupOf(int id) {
        if (id == 0) return null;
        for (Group g : groups) if (g.id == id) return g;
        return null;
    }

    private String groupTitle(Group g) {
        return g.name.isEmpty() ? "Unnamed group" : g.name;
    }

    private int tabsIn(Group g) {
        int n = 0;
        for (Tab t : tabs) if (t.group == g.id) n++;
        return n;
    }

    private void restoreGroups(JSONArray saved) {
        for (int i = 0; i < saved.length() && groups.size() < MAX_TABS; i++) {
            JSONObject o = saved.optJSONObject(i);
            if (o == null) continue;
            int id = o.optInt("id", 0);
            if (id <= 0 || groupOf(id) != null) continue;
            groups.add(new Group(id, TabGroups.cleanName(o.optString("name", "")), TabGroups.safeColor(o.optInt("color", 0))));
            if (id >= nextGroupId) nextGroupId = id + 1;
        }
    }

    /** Drops groups that have no tab left. */
    private void pruneGroups() {
        for (int i = groups.size() - 1; i >= 0; i--) {
            if (tabsIn(groups.get(i)) == 0) groups.remove(i);
        }
    }

    /** Moves the tab so it sits next to the other tabs of a group (or, leaving a group, right after it). */
    private void moveNextToGroup(Tab t, int group) {
        int[] ids = new int[tabs.size()];
        for (int i = 0; i < ids.length; i++) ids[i] = tabs.get(i).group;
        int from = tabs.indexOf(t);
        if (from < 0) return;
        int to = TabGroups.slot(ids, from, group);
        tabs.remove(from);
        tabs.add(Math.min(to, tabs.size()), t);
    }

    private void putInGroup(Tab t, Group g) {
        moveNextToGroup(t, g.id);
        t.group = g.id;
        pruneGroups(); // the group it came from may be empty now
    }

    private void addToGroup(Tab t, Group g) {
        putInGroup(t, g);
        toast("Tab added to " + groupTitle(g));
        refreshBar();
    }

    private void addTabsToGroup(List<Tab> ts, Group g) {
        if (ts.size() == 1) {
            addToGroup(ts.get(0), g);
            return;
        }
        for (Tab t : ts) putInGroup(t, g);
        toast(ts.size() + " tabs added to " + groupTitle(g));
        refreshBar();
    }

    private void removeFromGroup(Tab t) {
        if (t.group == 0) return;
        moveNextToGroup(t, t.group); // after the group's other tabs, so the group stays in one piece
        t.group = 0;
        pruneGroups();
        toast("Tab removed from group");
        refreshBar();
    }

    /** The first colour no group uses yet (not grey), so new groups are easy to tell apart. */
    private int freshColor() {
        for (int c = 1; c < TabGroups.COLORS.length; c++) {
            boolean used = false;
            for (Group g : groups) if (g.color == c) used = true;
            if (!used) return c;
        }
        return groups.size() % TabGroups.COLORS.length;
    }

    /**
     * A name and a colour for a group. With g null it makes a new group and puts addTo in it; otherwise it changes g.
     * done runs after a change, so the tab list can draw itself again.
     */
    private void showGroupEditor(final Group g, final Tab addTo, final Runnable done) {
        List<Tab> one = null;
        if (addTo != null) {
            one = new ArrayList<>();
            one.add(addTo);
        }
        showGroupEditor(g, one, done);
    }

    private void showGroupEditor(final Group g, final List<Tab> addTo, final Runnable done) {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(24), dp(8), dp(24), 0);

        final EditText name = new EditText(this);
        name.setHint("Group name");
        name.setSingleLine(true);
        name.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        name.setText(g == null ? "" : g.name);
        box.addView(name, new LinearLayout.LayoutParams(MATCH, WRAP));

        final int[] chosen = {g == null ? freshColor() : g.color};
        final ArrayList<TextView> swatches = new ArrayList<>();
        final Runnable mark = () -> {
            for (int i = 0; i < swatches.size(); i++) swatches.get(i).setText(i == chosen[0] ? "\u2713" : "");
        };
        LinearLayout line = null;
        for (int i = 0; i < TabGroups.COLORS.length; i++) {
            if (i % 5 == 0) {
                line = new LinearLayout(this);
                line.setOrientation(LinearLayout.HORIZONTAL);
                LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(MATCH, WRAP);
                llp.setMargins(0, dp(12), 0, 0);
                box.addView(line, llp);
            }
            final int index = i;
            TextView sw = new TextView(this);
            GradientDrawable gd = new GradientDrawable();
            gd.setShape(GradientDrawable.OVAL);
            gd.setColor(TabGroups.COLORS[i]);
            sw.setBackground(gd);
            sw.setGravity(Gravity.CENTER);
            sw.setTextColor(Color.WHITE);
            sw.setTextSize(16);
            sw.setContentDescription(TabGroups.COLOR_NAMES[i]);
            sw.setOnClickListener(v -> {
                chosen[0] = index;
                mark.run();
            });
            LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(dp(40), dp(40));
            slp.setMargins(0, 0, dp(12), 0);
            line.addView(sw, slp);
            swatches.add(sw);
        }
        mark.run();

        new AlertDialog.Builder(this)
                .setTitle(g == null ? "New tab group" : "Edit tab group")
                .setView(box)
                .setPositiveButton("Done", (d, w) -> {
                    String n = TabGroups.cleanName(name.getText().toString());
                    if (g == null) {
                        Group made = new Group(nextGroupId++, n, chosen[0]);
                        groups.add(made);
                        if (addTo != null && !addTo.isEmpty()) addTabsToGroup(addTo, made);
                    } else {
                        g.name = n;
                        g.color = chosen[0];
                    }
                    if (done != null) done.run();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    /** Choose a group for the tab, or make a new one. */
    private void showGroupPicker(final Tab t) {
        List<Tab> one = new ArrayList<>();
        one.add(t);
        showGroupPicker(one, null);
    }

    /** Choose a group for the tabs, or make a new one. done runs after the tabs were moved. */
    private void showGroupPicker(final List<Tab> ts, final Runnable done) {
        final ScrollView scroll = new ScrollView(this);
        final LinearLayout list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(list, new ViewGroup.LayoutParams(MATCH, WRAP));
        final AlertDialog[] dialog = new AlertDialog[1];

        for (final Group g : groups) {
            LinearLayout row = new LinearLayout(this);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setPadding(dp(24), 0, dp(24), 0);
            row.setMinimumHeight(dp(52));
            View d = dot(TabGroups.COLORS[g.color], 14);
            ((LinearLayout.LayoutParams) d.getLayoutParams()).setMargins(0, 0, dp(14), 0);
            row.addView(d);
            int n = tabsIn(g);
            TextView label = new TextView(this);
            label.setText(groupTitle(g) + " \u00b7 " + n + (n == 1 ? " tab" : " tabs"));
            label.setTextSize(15);
            label.setMaxLines(1);
            label.setEllipsize(TextUtils.TruncateAt.END);
            row.addView(label, new LinearLayout.LayoutParams(0, WRAP, 1f));
            row.setOnClickListener(v -> {
                dialog[0].dismiss();
                addTabsToGroup(ts, g);
                if (done != null) done.run();
            });
            list.addView(row, new LinearLayout.LayoutParams(MATCH, WRAP));
        }
        TextView fresh = new TextView(this);
        fresh.setText("New group");
        fresh.setTextSize(15);
        fresh.setTypeface(Typeface.DEFAULT_BOLD);
        fresh.setGravity(Gravity.CENTER_VERTICAL);
        fresh.setMinHeight(dp(52));
        fresh.setPadding(dp(24), 0, dp(24), 0);
        fresh.setOnClickListener(v -> {
            dialog[0].dismiss();
            showGroupEditor(null, ts, done);
        });
        list.addView(fresh, new LinearLayout.LayoutParams(MATCH, WRAP));

        dialog[0] = new AlertDialog.Builder(this)
                .setTitle(ts.size() == 1 ? "Add tab to group" : "Add tabs to group")
                .setView(scroll)
                .setNegativeButton("Cancel", null)
                .create();
        dialog[0].show();
    }

    private void showGroupActions(final Group g, final Runnable refresh) {
        new AlertDialog.Builder(this)
                .setTitle(groupTitle(g))
                .setItems(new CharSequence[]{"Rename or change colour", "Ungroup tabs", "Close group"}, (d, which) -> {
                    if (which == 0) {
                        showGroupEditor(g, (List<Tab>) null, refresh);
                    } else if (which == 1) {
                        for (Tab t : tabs) if (t.group == g.id) t.group = 0;
                        pruneGroups();
                        refresh.run();
                    } else {
                        for (Tab t : new ArrayList<>(tabs)) if (t.group == g.id) closeTab(t);
                        pruneGroups();
                        refresh.run();
                    }
                    refreshBar();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    // ------------------------------------------------------------ menu

    private void closeMenu() {
        if (menu != null) {
            menu.dismiss();
            menu = null;
        }
    }

    private void showMenu() {
        if (active == null) return;
        closeMenu();
        boolean web = Pages.isWeb(active.url);
        final String site = web ? Blocker.cleanSite(Uri.parse(active.url).getHost()) : null;
        MenuModel.State s = new MenuModel.State();
        s.web = web;
        s.starred = web && store.isBookmarked(active.url);
        s.canBack = active.view != null && active.view.canGoBack();
        s.canForward = active.view != null && active.view.canGoForward();
        s.loading = active.loading;
        s.updateReady = update.isReady();
        s.canMakeDefault = !isDefaultBrowser();
        s.blocked = active.blocked.get();
        s.site = site;
        s.paused = site != null && Blocker.pausedFor(addons.off, site);
        s.priv = active.priv;
        s.inGroup = active.group != 0;
        s.hasGroups = !groups.isEmpty();
        s.translated = active.tr != null && active.tr.isOn();
        s.listening = listenTab == active;
        s.reading = active.reading;
        s.desktop = active.desktop;
        s.canShortcut = canPinShortcut();
        menu = new MenuPopup(this, root, new MenuPopup.Colors(cSurface, cBg, cFg, cMuted, cAccent), id -> onMenuPick(id, site));
        menu.show(MenuModel.buttons(s), MenuModel.sections(s), insetTop, insetBottom);
    }

    private void onMenuPick(int id, String site) {
        if (active == null) return;
        switch (id) {
            case MenuModel.B_BACK:
                if (active.view != null && active.view.canGoBack()) active.view.goBack();
                break;
            case MenuModel.B_FORWARD:
                if (active.view != null && active.view.canGoForward()) active.view.goForward();
                break;
            case MenuModel.B_STAR:
                toggleBookmark();
                break;
            case MenuModel.B_RELOAD:
                if (active.view != null) {
                    if (active.loading) active.view.stopLoading();
                    else active.view.reload();
                }
                break;
            case MenuModel.R_SHARE:
                share(active.url);
                break;
            case MenuModel.R_FIND:
                showFind();
                break;
            case MenuModel.R_TRANSLATE:
                if (active.tr != null && active.tr.isOn()) {
                    active.tr.restore();
                    toast("Showing the original page");
                } else {
                    showTranslateDialog(active);
                }
                break;
            case MenuModel.R_LISTEN:
                toggleListening(active);
                break;
            case MenuModel.R_READER:
                toggleReading(active);
                break;
            case MenuModel.R_SHORTCUT:
                pinShortcut(active);
                break;
            case MenuModel.R_DESKTOP:
                toggleDesktop(active);
                break;
            case MenuModel.R_UPDATE:
                update.install();
                break;
            case MenuModel.R_NEWTAB:
                addTab(Pages.internal("newtab"), true);
                break;
            case MenuModel.R_INCOGNITO:
                newPrivateTab();
                break;
            case MenuModel.R_GROUP:
                if (active.priv) break;
                if (active.group != 0) removeFromGroup(active);
                else if (groups.isEmpty()) showGroupEditor(null, active, null);
                else showGroupPicker(active);
                break;
            case MenuModel.R_HISTORY:
                openPage("history");
                break;
            case MenuModel.R_BOOKMARKS:
                openPage("bookmarks");
                break;
            case MenuModel.R_DOWNLOADS:
                openPage("downloads");
                break;
            case MenuModel.R_EXTENSIONS:
                openPage("settings#extensions");
                break;
            case MenuModel.R_SITE:
                if (site != null) toggleSite(site);
                break;
            case MenuModel.R_DELETE:
                openPage("settings#privacy");
                break;
            case MenuModel.R_SETTINGS:
                openPage("settings");
                break;
            case MenuModel.R_HELP:
                openPage("help");
                break;
            case MenuModel.R_DEFAULT:
                makeDefault();
                break;
            default:
                break;
        }
    }

    /** True when Android already sends web links to RM Browser. */
    private boolean isDefaultBrowser() {
        try {
            RoleManager rm = (RoleManager) getSystemService(Context.ROLE_SERVICE);
            if (rm != null && rm.isRoleAvailable(RoleManager.ROLE_BROWSER)) return rm.isRoleHeld(RoleManager.ROLE_BROWSER);
        } catch (RuntimeException ignored) {
            // fall through to asking which app a web link would open in
        }
        try {
            ResolveInfo ri = getPackageManager().resolveActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("https://example.com/")), PackageManager.MATCH_DEFAULT_ONLY);
            return ri != null && ri.activityInfo != null && getPackageName().equals(ri.activityInfo.packageName);
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** Asks Android to make RM Browser the default browser. Android shows its own question, and RM Browser cannot answer it. */
    private void makeDefault() {
        try {
            RoleManager rm = (RoleManager) getSystemService(Context.ROLE_SERVICE);
            if (rm != null && rm.isRoleAvailable(RoleManager.ROLE_BROWSER)) {
                if (rm.isRoleHeld(RoleManager.ROLE_BROWSER)) {
                    toast("RM Browser is already your default browser");
                    return;
                }
                startActivityForResult(rm.createRequestRoleIntent(RoleManager.ROLE_BROWSER), REQ_DEFAULT);
                return;
            }
        } catch (RuntimeException ignored) {
            // fall through to the settings screen
        }
        try {
            startActivity(new Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS));
        } catch (RuntimeException e) {
            toast("Open Settings, then Apps, then Default apps, and choose RM Browser as the browser");
        }
    }

    private void toggleBookmark() {
        String u = active.url;
        if (!Pages.isWeb(u)) return;
        if (store.isBookmarked(u)) {
            store.removeBookmark(u);
            toast("Bookmark removed");
        } else {
            store.addBookmark(active.title.isEmpty() ? hostOf(u) : active.title, u);
            toast("Bookmark added");
        }
        store.save();
        pushAll();
    }

    private void share(String url) {
        try {
            Intent s = new Intent(Intent.ACTION_SEND);
            s.setType("text/plain");
            s.putExtra(Intent.EXTRA_TEXT, url);
            startActivity(Intent.createChooser(s, "Share link"));
        } catch (RuntimeException e) {
            toast("Could not share this link.");
        }
    }

    // ------------------------------------------------------------ the page rows of the menu

    // ---- Find in page

    private void showFind() {
        if (active == null || active.view == null) return;
        findBar.setVisibility(View.VISIBLE);
        findBox.requestFocus();
        findBox.post(() -> {
            InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) imm.showSoftInput(findBox, 0);
        });
        runFind();
    }

    private void closeFind() {
        if (findBar.getVisibility() != View.VISIBLE) return;
        findBar.setVisibility(View.GONE);
        findBox.setText("");
        findCount.setText("");
        if (active != null && active.view != null) active.view.clearMatches();
        hideKeyboard();
    }

    private void runFind() {
        if (active == null || active.view == null || findBar.getVisibility() != View.VISIBLE) return;
        String q = findBox.getText().toString();
        if (q.isEmpty()) {
            active.view.clearMatches();
            findCount.setText("");
        } else {
            active.view.findAllAsync(q);
        }
    }

    private void findStep(boolean forward) {
        if (active == null || active.view == null || findBox.getText().length() == 0) return;
        active.view.findNext(forward);
    }

    // ---- Desktop site

    /** Gives the web view the phone's user agent, or the desktop one when Desktop site is on for the tab. */
    private void applyAgent(WebView w, Tab t) {
        String base = mobileAgent == null ? "" : mobileAgent;
        w.getSettings().setUserAgentString(t.desktop ? PageTools.desktopAgent(base) : base);
    }

    private void toggleDesktop(Tab t) {
        if (t.view == null) return;
        t.desktop = !t.desktop;
        applyAgent(t.view, t);
        t.view.reload();
        toast(t.desktop ? "Asking sites for their desktop version" : "Asking sites for their phone version");
    }

    // ---- Add to Home screen

    private boolean canPinShortcut() {
        try {
            ShortcutManager sm = getSystemService(ShortcutManager.class);
            return sm != null && sm.isRequestPinShortcutSupported();
        } catch (RuntimeException e) {
            return false;
        }
    }

    private void pinShortcut(Tab t) {
        if (!Pages.isWeb(t.url) || t.priv) return;
        try {
            ShortcutManager sm = getSystemService(ShortcutManager.class);
            if (sm == null || !sm.isRequestPinShortcutSupported()) {
                toast("This home screen cannot take shortcuts.");
                return;
            }
            String host = hostOf(t.url);
            String label = PageTools.shortcutLabel(t.title, host);
            Intent open = new Intent(Intent.ACTION_VIEW, Uri.parse(t.url));
            open.setClass(this, MainActivity.class);
            ShortcutInfo info = new ShortcutInfo.Builder(this, PageTools.shortcutId(t.url))
                    .setShortLabel(label)
                    .setIcon(shortcutIcon(label, host))
                    .setIntent(open)
                    .build();
            if (sm.requestPinShortcut(info, null)) {
                // Some phones (Xiaomi) refuse in silence until "shortcuts" is allowed for the app, so say where to look.
                Toast.makeText(this, "If nothing appears, allow shortcuts for RM Browser in the phone's app settings.", Toast.LENGTH_LONG).show();
            } else {
                toast("The home screen did not accept the shortcut.");
            }
        } catch (RuntimeException e) {
            toast("Could not add a shortcut.");
        }
    }

    /** A round picture with the first letter of the page's name on the colour of its site. */
    private Icon shortcutIcon(String label, String host) {
        int size = 192;
        Bitmap b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(b);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setColor(PageTools.shortcutColor(host));
        c.drawCircle(size / 2f, size / 2f, size / 2f, p);
        p.setColor(Color.WHITE);
        p.setTextSize(104);
        p.setTextAlign(Paint.Align.CENTER);
        p.setTypeface(Typeface.DEFAULT_BOLD);
        Paint.FontMetrics fm = p.getFontMetrics();
        c.drawText(PageTools.shortcutLetter(label), size / 2f, size / 2f - (fm.ascent + fm.descent) / 2f, p);
        return Icon.createWithBitmap(b);
    }

    // ---- Reading mode

    /** Puts the page's article over the page in a clean layout, or takes it away again. */
    private void toggleReading(final Tab t) {
        if (t.view == null || readerScript.isEmpty()) {
            toast("Reading mode is not available.");
            return;
        }
        final boolean dark = isDark() || t.priv;
        t.view.evaluateJavascript(PageTools.readerCall(readerScript, "show", dark), value -> {
            String a = PageTools.readerAnswer(value);
            if ("on".equals(a)) {
                t.reading = true;
            } else if ("off".equals(a)) {
                t.reading = false;
            } else {
                t.reading = false;
                toast("Reading mode is not available for this page.");
            }
        });
    }

    // ---- Listen to this page

    private void toggleListening(final Tab t) {
        if (listenTab != null) {
            stopListening();
            toast("Stopped reading");
            return;
        }
        if (t.view == null || readerScript.isEmpty()) {
            toast("Listening is not available.");
            return;
        }
        t.view.evaluateJavascript(PageTools.readerCall(readerScript, "text", false), value -> {
            String[] r = PageTools.readerText(value);
            if (r == null) {
                toast("There is no text to read aloud on this page.");
                return;
            }
            if (t.view == null || t != active) return; // the person has moved on
            startListening(t, r[0], r[2]);
        });
    }

    private int speechLimit() {
        return Math.min(3500, TextToSpeech.getMaxSpeechInputLength());
    }

    private void startListening(Tab t, final String lang, String text) {
        final List<String> parts = PageTools.chunks(text, speechLimit());
        if (parts.isEmpty()) {
            toast("There is no text to read aloud on this page.");
            return;
        }
        stopListening();
        listenTab = t;
        final int mine = ++ttsRun;
        ttsAfter = () -> speakParts(mine, lang, parts);
        toast("Reading this page aloud");
        if (tts != null && ttsReady) {
            Runnable go = ttsAfter;
            ttsAfter = null;
            go.run();
        } else if (tts == null) {
            ttsReady = false;
            tts = new TextToSpeech(this, status -> runOnUiThread(() -> onTtsInit(status)));
        }
    }

    private void onTtsInit(int status) {
        if (status != TextToSpeech.SUCCESS) {
            if (tts != null) tts.shutdown();
            tts = null;
            ttsReady = false;
            ttsAfter = null;
            listenTab = null;
            toast("This phone has no text-to-speech voice. Add one in Android's settings.");
            return;
        }
        ttsReady = true;
        tts.setOnUtteranceProgressListener(new UtteranceProgressListener() {
            @Override
            public void onStart(String id) {}

            @Override
            public void onDone(final String id) {
                runOnUiThread(() -> {
                    // The last piece finished: the page has been read to the end.
                    if (id != null && id.equals(ttsLast) && listenTab != null) listenTab = null;
                });
            }

            @Override
            public void onError(final String id) {
                runOnUiThread(() -> {
                    if (id != null && id.startsWith("rm" + ttsRun + "_")) {
                        stopListening();
                        toast("Could not read this page aloud.");
                    }
                });
            }
        });
        Runnable go = ttsAfter;
        ttsAfter = null;
        if (go != null) go.run();
    }

    private void speakParts(int mine, String lang, List<String> parts) {
        if (mine != ttsRun || tts == null || !ttsReady) return;
        String tag = PageTools.speechTag(lang);
        int ok = TextToSpeech.LANG_NOT_SUPPORTED;
        if (!tag.isEmpty()) ok = tts.setLanguage(Locale.forLanguageTag(tag));
        if (ok < TextToSpeech.LANG_AVAILABLE) {
            // No voice for the page's language: the phone's own language is the next best thing.
            int d = tts.setLanguage(Locale.getDefault());
            if (d < TextToSpeech.LANG_AVAILABLE) {
                listenTab = null;
                toast("No voice for this page's language. Add one in Android's text-to-speech settings.");
                return;
            }
            if (!tag.isEmpty()) toast("No voice for this page's language, so the phone's voice reads it.");
        }
        ttsLast = "rm" + mine + "_" + (parts.size() - 1);
        for (int i = 0; i < parts.size(); i++) {
            tts.speak(parts.get(i), i == 0 ? TextToSpeech.QUEUE_FLUSH : TextToSpeech.QUEUE_ADD, null, "rm" + mine + "_" + i);
        }
    }

    /** Stops the voice and forgets what was queued. Safe to call at any time. */
    private void stopListening() {
        ttsRun++;
        ttsAfter = null;
        listenTab = null;
        if (tts != null && ttsReady) {
            try {
                tts.stop();
            } catch (RuntimeException ignored) {
                // nothing to stop
            }
        }
    }

    // ------------------------------------------------------------ passwords, addresses and languages

    /** Builds the password manager and joins it to this window (see Autofill.Host for what it may ask). */
    private Autofill makeAutofill() {
        return new Autofill(new File(getFilesDir(), "vault.bin"), new KeystoreAead(), new Autofill.Settings() {
            @Override
            public boolean offerSave() {
                return store.flag("offer_save_passwords");
            }

            @Override
            public boolean fillPasswords() {
                return store.flag("autofill_passwords");
            }

            @Override
            public boolean fillAddresses() {
                return store.flag("autofill_addresses");
            }
        }, new Autofill.Host() {
            @Override
            public void toast(Object page, String msg) {
                toastPage((Tab) page, msg);
            }

            @Override
            public void sendPage(Object page, String json) {
                try {
                    send((Tab) page, new JSONObject(json));
                } catch (JSONException e) {
                    // not a message
                }
            }

            @Override
            public void pushAll() {
                MainActivity.this.pushAll();
            }

            @Override
            public String tabUrl(Object tab) {
                String u = ((Tab) tab).url;
                return u == null ? "" : u;
            }

            @Override
            public boolean tabPrivate(Object tab) {
                return ((Tab) tab).priv;
            }

            @Override
            public boolean tabActive(Object tab) {
                return tab == active && resumed;
            }

            @Override
            public void runScript(Object tab, String js) {
                Tab t = (Tab) tab;
                if (t.view == null) return;
                t.view.evaluateJavascript(js, null);
                t.view.requestFocus();
            }

            @Override
            public void showSuggestions(final Object tab, String host, boolean addr, List<String[]> items) {
                bars.showSuggestions(host, addr, items, new BottomBars.Pick() {
                    @Override
                    public void pick(int id) {
                        autofill.fill(tab, id);
                    }
                }, new Runnable() {
                    @Override
                    public void run() {
                        autofill.dismissSuggestions();
                    }
                });
            }

            @Override
            public void hideSuggestions() {
                bars.hideSuggestions();
            }

            @Override
            public void askSave(Object tab, String host, String user, boolean update) {
                askSaveDialog(host, user, update);
            }

            @Override
            public String nowHuman() {
                return Store.nowHuman();
            }

            @Override
            public long nowMs() {
                return System.currentTimeMillis();
            }
        });
    }

    /** "Save password?" The browser asks, in its own dialog; the page cannot see it or answer it. */
    private void askSaveDialog(String host, String user, boolean update) {
        String who = user.isEmpty() ? host : host + "\n" + user;
        new AlertDialog.Builder(this)
                .setTitle(update ? "Update password?" : "Save password?")
                .setMessage(who)
                .setPositiveButton(update ? "Update" : "Save", (d, w) -> autofill.saveAnswer(Autofill.ANSWER_SAVE))
                .setNeutralButton("Never", (d, w) -> autofill.saveAnswer(Autofill.ANSWER_NEVER))
                .setNegativeButton("Not now", (d, w) -> autofill.saveAnswer(Autofill.ANSWER_NOT_NOW))
                .setOnCancelListener(d -> autofill.saveAnswer(Autofill.ANSWER_NOT_NOW))
                .show();
    }

    /**
     * Gives every web page of the tab a channel to the browser ("rmweb") and a script that runs before the page's own.
     * Only the top page of a tab is listened to, and a message counts only for the site the tab shows.
     */
    private void installWebChannel(final Tab t, WebView w) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return;
        Set<String> all = Collections.singleton("*");
        WebViewCompat.addWebMessageListener(w, WebScript.CHANNEL, all, new WebViewCompat.WebMessageListener() {
            @Override
            public void onPostMessage(WebView view, WebMessageCompat message, Uri sourceOrigin,
                                      boolean isMainFrame, JavaScriptReplyProxy replyProxy) {
                if (!isMainFrame) return;
                String data = message.getData();
                if (data != null) onWebMessage(t, sourceOrigin.toString(), data);
            }
        });
        refreshWebScript(t);
    }

    /** (Re)installs the start-of-page script of one tab. It takes effect from the next page the tab loads. */
    private void refreshWebScript(Tab t) {
        if (t.view == null || !WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) return;
        try {
            if (t.webScript != null) t.webScript.remove();
        } catch (RuntimeException e) {
            // already gone
        }
        List<String> langs = store.languages();
        String script = WebScript.build(autofillJs, langJs, Languages.isDefault(langs) ? null : langs,
                store.flag("spell_check"), store.flag("use_translate"));
        t.webScript = WebViewCompat.addDocumentStartJavaScript(t.view, script, Collections.singleton("*"));
    }

    private void refreshWebScripts() {
        for (Tab t : tabs) refreshWebScript(t);
    }

    /** A web page sent a message through the "rmweb" channel. */
    private void onWebMessage(Tab t, String sourceOrigin, String body) {
        if (body.startsWith(PasswordRules.WEB_PREFIX)) {
            autofill.onWebMessage(t, sourceOrigin, true, body);
        } else if (body.startsWith(Languages.WEB_PREFIX)) {
            onPageLanguage(t, sourceOrigin, body.substring(Languages.WEB_PREFIX.length()));
        }
    }

    /** The page script saw what language a page is in: offer to translate it, or translate it when the person said "always". */
    private void onPageLanguage(Tab t, String sourceOrigin, String json) {
        String shown = Languages.originOf(t.url);
        if (shown == null || !shown.equals(Languages.originOf(sourceOrigin))) return;
        if (t.tr != null && t.tr.isOn()) return;
        String[] a = Languages.pageSeen(json, store.flag("use_translate"), t.priv, t == active && resumed, t.url,
                store.languages(), store.translateTarget(), store.translateAlways(), store.translateNever());
        if (a == null || pageTrScript.isEmpty()) return;
        if ("auto".equals(a[0])) {
            translator(t).start(a[2]);
            toast("Translating this page to " + Languages.name(a[2]) + "\u2026");
        } else {
            showOffer(t, a);
        }
    }

    private void showOffer(final Tab t, final String[] a) {
        offerNow = a;
        offerTab = t;
        final String from = Languages.name(a[1]), to = Languages.name(a[2]);
        bars.showOffer("This page is in " + from + ". Translate it to " + to + "?", "Translate", new Runnable() {
            @Override
            public void run() {
                hideOffer();
                if (t.view == null) return;
                translator(t).start(a[2]);
                toast("Translating this page\u2026");
            }
        }, new Runnable() {
            @Override
            public void run() {
                offerMore(t, a);
            }
        }, new Runnable() {
            @Override
            public void run() {
                hideOffer();
            }
        });
    }

    private void offerMore(final Tab t, final String[] a) {
        final String from = Languages.name(a[1]);
        String[] items = {"Translate to another language\u2026", "Always translate " + from, "Never translate " + from};
        new AlertDialog.Builder(this)
                .setTitle("Translate this page")
                .setItems(items, (d, which) -> {
                    hideOffer();
                    if (which == 0) {
                        showTranslateDialog(t);
                        return;
                    }
                    store.languageCommand("trAdd", a[1], which == 1 ? "always" : "never", "");
                    store.save();
                    pushAll();
                    if (which == 1 && t.view != null) {
                        translator(t).start(a[2]);
                        toast("Translating this page\u2026");
                    }
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void hideOffer() {
        offerNow = null;
        offerTab = null;
        bars.hideOffer();
    }

    // ---- Translate

    private void showTranslateDialog(final Tab t) {
        if (t.view == null || pageTrScript.isEmpty()) {
            toast("Translating is not available.");
            return;
        }
        final List<String[]> langs = PageTools.languageList(Locale.getDefault().toLanguageTag());
        String[] names = new String[langs.size()];
        for (int i = 0; i < names.length; i++) names[i] = langs.get(i)[1];
        new AlertDialog.Builder(this)
                .setTitle("Translate with Google to…")
                .setItems(names, (d, which) -> {
                    if (t.view == null) return;
                    translator(t).start(langs.get(which)[0]);
                    toast("Translating this page…");
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    /** The translator of a tab, made the first time it is asked for. */
    private PageTranslator translator(final Tab t) {
        if (t.tr != null) return t.tr;
        if (netPool == null) {
            netPool = Executors.newFixedThreadPool(3, new ThreadFactory() {
                @Override
                public Thread newThread(Runnable r) {
                    Thread th = new Thread(r, "rm-translate");
                    th.setDaemon(true);
                    return th;
                }
            });
        }
        t.tr = new PageTranslator(new PageTranslator.Host() {
            @Override
            public void run(String js, ValueCallback<String> result) {
                if (t.view == null) {
                    // always answer, so the translator never waits for a page that is gone
                    if (result != null) result.onReceiveValue(null);
                    return;
                }
                t.view.evaluateJavascript(js, result);
            }

            @Override
            public void post(Runnable r, long delayMs) {
                root.postDelayed(r, Math.max(0L, delayMs));
            }

            @Override
            public boolean live() {
                return t.view != null && t == active && resumed;
            }

            @Override
            public void changed() {
                // the menu reads the state when it opens, so there is nothing to refresh
            }

            @Override
            public void say(String text) {
                toast(text);
            }
        }, netFetcher, netPool, pageTrScript);
        return t.tr;
    }

    // ------------------------------------------------------------ web views

    private static String cleanAgent(String ua) {
        if (ua == null) return "";
        // Many sites refuse to sign in inside a plain web view. Browsers do not say "wv".
        return ua.replace("; wv)", ")").replace(" Version/4.0", "");
    }

    /** Makes the tab's web view when it has none. False when a private tab could not get its own storage. */
    private boolean ensureView(Tab t) {
        if (t.view != null) return true;
        WebView w = new WebView(this);
        if (t.priv) {
            // First thing, before the web view does anything: its own storage, apart from every other tab.
            try {
                privProfile.attach(w);
            } catch (RuntimeException e) {
                w.destroy();
                return false;
            }
            // Keep what is typed in a private tab away from Android's autofill service.
            w.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        }
        t.view = w;
        w.setBackgroundColor(cSurface);
        configure(w, t);
        w.loadUrl(t.url);
        return true;
    }

    private void configure(final WebView w, final Tab t) {
        WebSettings s = w.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setBuiltInZoomControls(true);
        s.setDisplayZoomControls(false);
        s.setUseWideViewPort(true);
        s.setLoadWithOverviewMode(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setMediaPlaybackRequiresUserGesture(true);
        s.setTextZoom(store.zoom());
        applyCookies(w, t);
        if (mobileAgent == null) mobileAgent = cleanAgent(s.getUserAgentString());
        applyAgent(w, t);
        w.setFindListener((ordinal, count, done) -> {
            if (t == active && findBar.getVisibility() == View.VISIBLE) findCount.setText(PageTools.findLabel(ordinal, count));
        });

        w.setWebViewClient(new WebViewClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                Uri u = request.getUrl();
                WebResourceResponse own = Pages.serve(MainActivity.this, u);
                if (own != null) return own;
                // Ads and trackers: a request on the block list gets an empty answer and never loads.
                String scheme = u.getScheme();
                if (!"http".equals(scheme) && !"https".equals(scheme)) return null;
                String host = u.getHost();
                if (request.isForMainFrame()) {
                    t.pageHost = Blocker.cleanSite(host);
                    return null;
                }
                AddonCfg c = addons;
                if (c == null || blocker == null || (!c.ads && !c.trk)) return null;
                String page = t.pageHost;
                if (page != null && Blocker.pausedFor(c.off, page)) return null;
                if (blocker.blocks(host, u.getPath(), page, c.ads, c.trk)) {
                    t.blocked.incrementAndGet();
                    return Pages.blocked();
                }
                return null;
            }

            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                return handleLink(request);
            }

            @Override
            public void onPageStarted(WebView view, String url, Bitmap favicon) {
                t.url = url;
                t.loading = true;
                t.progress = 5;
                t.blocked.set(0);
                t.pageHost = Pages.isWeb(url) ? Blocker.cleanSite(Uri.parse(url).getHost()) : null;
                // A new page: Reading mode, a translation and the voice belonged to the one that was here.
                t.reading = false;
                if (t.tr != null) t.tr.stop();
                if (listenTab == t) stopListening();
                if (t == active) closeFind();
                autofill.pageChanged(t);
                if (offerTab == t) hideOffer();
                injectAddons(view, url);
                if (t.desktop && Pages.isWeb(url)) view.evaluateJavascript(PageTools.VIEWPORT_JS, null);
                if (t == active) refreshBar();
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                t.loading = false;
                t.progress = 100;
                injectAddons(view, url); // does nothing when the page already has it
                if (t.desktop && Pages.isWeb(url)) view.evaluateJavascript(PageTools.VIEWPORT_JS, null);
                if (Pages.isWeb(url) && !t.priv) {
                    store.setHistoryTitle(url, view.getTitle());
                    store.save();
                }
                if (t == active) refreshBar();
            }

            @Override
            public void doUpdateVisitedHistory(WebView view, String url, boolean isReload) {
                t.url = url;
                if (Pages.isWeb(url) && !t.priv) {
                    store.pushHistory(url, hostOf(url));
                    store.save();
                    pushAll();
                }
                if (t == active) refreshBar();
            }
        });

        w.setWebChromeClient(new WebChromeClient() {
            @Override
            public void onProgressChanged(WebView view, int newProgress) {
                t.progress = newProgress;
                if (t == active) refreshProgress();
            }

            @Override
            public void onReceivedTitle(WebView view, String title) {
                t.title = title == null ? "" : title;
                if (Pages.isWeb(t.url) && !t.priv) store.setHistoryTitle(t.url, t.title);
            }

            @Override
            public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback, FileChooserParams params) {
                if (fileCallback != null) fileCallback.onReceiveValue(null);
                fileCallback = callback;
                try {
                    startActivityForResult(params.createIntent(), REQ_FILE);
                } catch (RuntimeException e) {
                    fileCallback = null;
                    return false;
                }
                return true;
            }

            // A page asks for the location, the camera or the microphone: see SiteAccess and SitePerms.
            @Override
            public void onGeolocationPermissionsShowPrompt(String origin, GeolocationPermissions.Callback callback) {
                siteAccess().location(inFront(t), t.priv, t.url, origin, callback);
            }

            @Override
            public void onGeolocationPermissionsHidePrompt() {
                siteAccess().geoHidden();
            }

            @Override
            public void onPermissionRequest(PermissionRequest request) {
                siteAccess().web(inFront(t), t.priv, t.url, request);
            }

            @Override
            public void onPermissionRequestCanceled(PermissionRequest request) {
                siteAccess().canceled(request);
            }

            @Override
            public void onShowCustomView(View view, CustomViewCallback callback) {
                showCustomView(view, callback);
            }

            @Override
            public void onHideCustomView() {
                hideCustomView();
            }
        });

        w.setDownloadListener((url, userAgent, contentDisposition, mimeType, contentLength) ->
                startDownload(t, url, userAgent, contentDisposition, mimeType));

        // window.ipc exists only for pages from https://app.localhost, which are the browser's own pages.
        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            Set<String> origins = Collections.singleton(Pages.ORIGIN);
            WebViewCompat.addWebMessageListener(w, "ipc", origins, new WebViewCompat.WebMessageListener() {
                @Override
                public void onPostMessage(WebView view, WebMessageCompat message, Uri sourceOrigin,
                                          boolean isMainFrame, JavaScriptReplyProxy replyProxy) {
                    if (!isMainFrame) return;
                    if (!"https".equals(sourceOrigin.getScheme()) || !"app.localhost".equals(sourceOrigin.getHost())) return;
                    String data = message.getData();
                    if (data != null) onIpc(t, data);
                }
            });
        } else {
            toast("Please update Android System WebView in Google Play. The browser pages need it.");
        }
        installWebChannel(t, w);
    }

    // ------------------------------------------------------------ add-ons

    /** Reads the add-on settings for the threads that answer requests. Call after any change to them. */
    /** True while every page of this app goes through the saved proxy. */
    private boolean proxyActive;
    /** The saved proxy did not answer when it was switched on, so pages open directly. */
    private boolean proxyFellBack;

    /** Looks at the proxy on a helper thread so that the main thread is never in the network code. */
    private boolean proxyAnswers(final String kind, final String host, final String port) {
        final java.util.concurrent.atomic.AtomicBoolean ok = new java.util.concurrent.atomic.AtomicBoolean(false);
        Thread th = new Thread(() -> ok.set(ProxyTool.answers(kind, host, port)));
        th.start();
        try {
            th.join(2500);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        return ok.get();
    }

    /**
     * Sends the web views through the saved proxy, or back to a direct connection. Returns null when that worked
     * and a sentence for the person when it did not.
     */
    private String applyProxy() {
        JSONObject st = store.settings();
        boolean on = st.optBoolean("proxy_on", false);
        String host = ProxyTool.cleanHost(st.optString("proxy_host", ""));
        String port = ProxyTool.cleanPort(st.optString("proxy_port", ""));
        proxyActive = false;
        proxyFellBack = false;
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) {
            return on ? "This phone's web view cannot use a proxy. Updating Android System WebView may fix that." : null;
        }
        java.util.concurrent.Executor now = Runnable::run;
        try {
            if (!on || host == null || port == null) {
                ProxyController.getInstance().clearProxyOverride(now, () -> { });
                return null;
            }
            String kind = st.optString("proxy_kind", "socks5");
            // A proxy that is not there would leave every page failing. Unless the person asked for that
            // ("strict"), look first and open pages directly when nothing answers.
            if (!st.optBoolean("proxy_strict", false) && !proxyAnswers(kind, host, port)) {
                ProxyController.getInstance().clearProxyOverride(now, () -> { });
                proxyFellBack = true;
                return "The proxy at " + host + ":" + port + " did not answer, so pages open directly for now. "
                        + "Start it, then press Save.";
            }
            for (String rule : ProxyTool.rules(kind, host, port)) {
                try {
                    ProxyConfig cfg = new ProxyConfig.Builder().addProxyRule(rule).build();
                    ProxyController.getInstance().setProxyOverride(cfg, now, () -> { });
                    proxyActive = true;
                    return null;
                } catch (IllegalArgumentException e) {
                    // this web view does not know that form of rule: try the next one
                }
            }
            return "This phone's web view did not accept that proxy.";
        } catch (UnsupportedOperationException e) {
            return "This phone's web view cannot use a proxy. Updating Android System WebView may fix that.";
        }
    }

    private void refreshAddons() {
        addons = new AddonCfg(store.flag("block_ads"), store.flag("block_trackers"), store.flag("block_popups"),
                store.flag("hide_cookie_popups"), store.flag("dark_pages"), store.offSites());
    }

    /** Every web page is loaded again when its tab is next used, so it follows the new add-on settings. */
    private void markAddonsStale() {
        for (Tab t : tabs) t.stale = true;
    }

    /**
     * Runs ui/addons.js in a web page: hides ad boxes and cookie banners, blocks pop-ups, makes dark pages and
     * skips video ads on YouTube. (Requests are blocked separately, in shouldInterceptRequest.)
     */
    private void injectAddons(WebView view, String url) {
        AddonCfg c = addons;
        if (c == null || addonScript.isEmpty() || !Pages.isWeb(url)) return;
        try {
            JSONObject o = new JSONObject();
            Store.put(o, "ads", c.ads);
            Store.put(o, "trk", c.trk);
            Store.put(o, "pop", c.pop);
            Store.put(o, "cookies", c.cookies);
            Store.put(o, "dark", c.dark);
            JSONArray off = new JSONArray();
            for (String h : c.off) off.put(h);
            Store.put(o, "off", off);
            String js = "window.__RM_CFG=" + o + ";window.__RM_LIST=" + JSONObject.quote(blocker.raw) + ";\n" + addonScript;
            view.evaluateJavascript(js, null);
        } catch (RuntimeException e) {
            // an add-on must never stop a page from loading
        }
    }

    /** Menu item: pauses the add-ons on a site, or turns them back on. The page loads again. */
    private void toggleSite(String site) {
        store.toggleSite(site);
        store.save();
        refreshAddons();
        markAddonsStale();
        if (active != null) {
            active.stale = false;
            if (active.view != null) active.view.reload();
        }
        pushAll();
    }

    /** Links that are not web pages (mailto:, tel:, other apps). Web pages load in the tab as usual. */
    private boolean handleLink(WebResourceRequest r) {
        Uri u = r.getUrl();
        String scheme = u.getScheme() == null ? "" : u.getScheme();
        if (scheme.equals("http") || scheme.equals("https") || scheme.equals("about") || scheme.equals("blob")
                || scheme.equals("data") || scheme.equals("javascript")) {
            return false;
        }
        if (scheme.equals("file") || scheme.equals("content")) return true;
        if (!r.hasGesture()) return true; // a page may not open other apps by itself
        try {
            Intent i = scheme.equals("intent")
                    ? Intent.parseUri(u.toString(), Intent.URI_INTENT_SCHEME)
                    : new Intent(Intent.ACTION_VIEW, u);
            i.addCategory(Intent.CATEGORY_BROWSABLE);
            i.setComponent(null);
            i.setSelector(null);
            startActivity(i);
        } catch (Exception e) {
            toast("No app can open this link.");
        }
        return true;
    }

    private SiteAccess siteAccess() {
        if (siteAccess == null) siteAccess = new SiteAccess(this, store);
        return siteAccess;
    }

    /** The tab is the one the person is looking at: in front, and not hidden behind the tab switcher. */
    private boolean inFront(Tab t) {
        return t == active && !(grid != null && grid.isShowing());
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == Notifier.REQUEST_CODE) {
            boolean yes = grantResults != null && grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED;
            if (!yes) toast("Notifications are off. Turn on Show notifications on the next page to get update alerts.");
            openNotificationSettings(); // either way: the page shows the person where things stand
            return;
        }
        siteAccess().onResult(requestCode);
    }

    /** Third-party cookies for one web view: Settings, Site settings, Third-party cookies. */
    private void applyCookies(WebView w, Tab t) {
        String mode = store.setting("cookies_3p");
        boolean accept = "allow".equals(mode) || ("incognito".equals(mode) && !t.priv);
        CookieManager.getInstance().setAcceptThirdPartyCookies(w, accept);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_FILE && fileCallback != null) {
            fileCallback.onReceiveValue(WebChromeClient.FileChooserParams.parseResult(resultCode, data));
            fileCallback = null;
        }
    }

    // ------------------------------------------------------------ downloads

    private void startDownload(Tab t, String url, String userAgent, String contentDisposition, String mimeType) {
        if (url == null || !(url.startsWith("http://") || url.startsWith("https://"))) {
            toast("This kind of download is not supported yet.");
            return;
        }
        try {
            String name = URLUtil.guessFileName(url, contentDisposition, mimeType);
            DownloadManager.Request r = new DownloadManager.Request(Uri.parse(url));
            if (mimeType != null && !mimeType.isEmpty()) r.setMimeType(mimeType);
            // A private tab signs in with its own cookies, not the shared ones.
            String cookie = t.priv ? privProfile.cookies(url) : CookieManager.getInstance().getCookie(url);
            if (cookie != null) r.addRequestHeader("Cookie", cookie);
            if (userAgent != null) r.addRequestHeader("User-Agent", userAgent);
            r.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
            r.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name);
            DownloadManager dm = (DownloadManager) getSystemService(Context.DOWNLOAD_SERVICE);
            if (dm == null) {
                toast("Downloads are not available on this phone.");
                return;
            }
            dm.enqueue(r);
            if (!t.priv) { // the file still lands in Downloads, but a private tab keeps no list of it
                store.addDownload(name);
                store.save();
                pushAll();
            }
            toast("Downloading " + name);
        } catch (RuntimeException e) {
            toast("Could not start the download.");
        }
    }

    private void openDownloads() {
        try {
            startActivity(new Intent(DownloadManager.ACTION_VIEW_DOWNLOADS));
        } catch (RuntimeException e) {
            toast("Open the Downloads app to see your files.");
        }
    }

    // ------------------------------------------------------------ talking to the pages

    private void send(Tab t, JSONObject msg) {
        if (t.view == null) return;
        t.view.evaluateJavascript("window.__recv && window.__recv(" + msg.toString() + ")", null);
    }

    private long versionCode() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).getLongVersionCode();
        } catch (PackageManager.NameNotFoundException e) {
            return 0;
        }
    }

    private JSONObject updateInfo() {
        JSONObject u = new JSONObject();
        String version = "";
        try {
            PackageInfo pi = getPackageManager().getPackageInfo(getPackageName(), 0);
            if (pi.versionName != null) version = pi.versionName;
        } catch (PackageManager.NameNotFoundException e) {
            // keep the empty value
        }
        Store.put(u, "version", version);
        Store.put(u, "build", versionCode());
        Store.put(u, "arch", Build.SUPPORTED_ABIS.length > 0 ? Build.SUPPORTED_ABIS[0] : "");
        Store.put(u, "enabled", update.enabled());
        Store.put(u, "self", false);
        Store.put(u, "info", update.info());
        return u;
    }

    private void pushState(Tab t) {
        JSONObject msg = new JSONObject();
        Store.put(msg, "type", "state");
        JSONObject st = store.pageState();
        JSONObject px = new JSONObject();
        Store.put(px, "active", proxyActive);
        Store.put(px, "fellBack", proxyFellBack && store.settings().optBoolean("proxy_on", false));
        Store.put(px, "restart", false); // a phone uses a new proxy at once
        Store.put(st, "proxy", px);
        try {
            Store.put(st, "pw", new JSONObject(autofill.stateJson()));
        } catch (JSONException e) {
            // the pages then show an empty list
        }
        Store.put(msg, "state", st);
        Store.put(msg, "os", "android");
        Store.put(msg, "update", updateInfo());
        send(t, msg);
    }

    private void pushAll() {
        for (Tab t : tabs) {
            if (t.view != null && Pages.isInternal(t.url)) pushState(t);
        }
    }

    private void toastPage(Tab t, String text) {
        JSONObject msg = new JSONObject();
        Store.put(msg, "type", "toast");
        Store.put(msg, "msg", text);
        send(t, msg);
    }

    private static boolean oneOf(String v, String... options) {
        for (String o : options) {
            if (o.equals(v)) return true;
        }
        return false;
    }

    /** A message from one of the browser's own pages. */
    private void onIpc(Tab t, String data) {
        JSONObject v;
        try {
            v = new JSONObject(data);
        } catch (JSONException e) {
            return;
        }
        switch (v.optString("cmd", "")) {
            case "getState":
                pushState(t);
                break;
            case "search":
            case "openUrl": {
                String url = Pages.resolve(v.optString("text", ""), store);
                if (url != null) load(t, url);
                break;
            }
            case "focusBar":
                // the search box on the start page was tapped: typing goes in the address bar, like Chrome
                if (t == active) focusAddressBar();
                break;
            case "startFresh":
                load(t, Pages.internal("newtab"));
                break;
            case "setSetting":
                setSetting(v);
                break;
            // Unblock sites: save the proxy and use it at once.
            case "proxySet": {
                boolean on = v.optBoolean("on", false);
                String kind = ProxyTool.cleanKind(v.optString("kind", ""));
                String host = ProxyTool.cleanHost(v.optString("host", ""));
                String port = ProxyTool.cleanPort(v.optString("port", ""));
                if (on && (host == null || port == null)) {
                    toastPage(t, "Type the proxy address and port first, for example 127.0.0.1 and 40000.");
                    break;
                }
                JSONObject st = store.settings();
                Store.put(st, "proxy_on", on);
                Store.put(st, "proxy_strict", v.optBoolean("strict", false));
                Store.put(st, "proxy_kind", kind);
                if (host != null) Store.put(st, "proxy_host", host);
                else if (v.optString("host", "").trim().isEmpty()) Store.put(st, "proxy_host", "");
                if (port != null) Store.put(st, "proxy_port", port);
                else if (v.optString("port", "").trim().isEmpty()) Store.put(st, "proxy_port", "");
                String problem = applyProxy();
                if (problem != null) {
                    // an unanswered proxy stays switched on (pages open directly and the card says so);
                    // a web view that cannot use a proxy at all switches it off
                    if (!proxyFellBack) {
                        Store.put(st, "proxy_on", false);
                        applyProxy();
                    }
                    toastPage(t, problem);
                }
                store.save();
                markAddonsStale();
                pushAll();
                break;
            }
            // "Check": look at the proxy on a worker thread, then answer with a message.
            case "proxyCheck": {
                final String kind = v.optString("kind", ""), host = v.optString("host", ""), port = v.optString("port", "");
                new Thread(() -> {
                    final String msg = ProxyTool.check(kind, host, port);
                    runOnUiThread(() -> {
                        if (t.view != null) toastPage(t, msg);
                    });
                }).start();
                break;
            }
            case "proxyRestart":
                break; // not needed on a phone
            case "addonSite": {
                String raw = v.optString("host", "").trim();
                String host = Blocker.cleanSite(raw.contains("://") ? Uri.parse(raw).getHost() : raw);
                if (host == null) {
                    toastPage(t, "That is not a site address. Try something like example.com");
                    break;
                }
                store.setSite(host, v.optBoolean("off", true));
                store.save();
                refreshAddons();
                markAddonsStale();
                pushAll();
                break;
            }
            // Site settings: a site's own choice, taking one back, taking them all back.
            case "sitePerm": {
                int perm = SitePerms.permOf(v.optString("perm", ""));
                int value = SitePerms.valueOf(v.optString("value", ""));
                String site = SitePerms.cleanSite(v.optString("site", ""));
                if (perm < 0 || value < 0 || site == null) break;
                SitePerms sp = SitePerms.fromJson(store.settings().optJSONObject("site_perms"));
                if (!sp.set(site, perm, value)) toastPage(t, "Too many sites have a saved choice. Reset some first.");
                saveSitePerms(sp);
                break;
            }
            case "siteReset": {
                String site = SitePerms.cleanSite(v.optString("site", ""));
                if (site == null) break;
                SitePerms sp = SitePerms.fromJson(store.settings().optJSONObject("site_perms"));
                sp.remove(site);
                saveSitePerms(sp);
                break;
            }
            case "siteResetAll":
                saveSitePerms(new SitePerms());
                break;
            case "notifSettings":
                if (!Notifier.askPermission(this)) openNotificationSettings();
                break;
            case "appSettings":
                openAppSettings();
                break;
            case "clearHistory":
                store.clearHistory();
                store.save();
                pushAll();
                toastPage(t, "Browsing history cleared");
                break;
            case "removeBookmark":
                store.removeBookmark(v.optString("url", ""));
                store.save();
                pushAll();
                break;
            case "openDownloads":
                openDownloads();
                break;
            case "checkUpdate":
                update.check(true);
                break;
            case "downloadUpdate":
                update.download();
                break;
            case "installUpdate":
                update.install();
                break;
            case "setUpdateAuto":
                Store.put(store.updates(), "auto", v.optBoolean("value", true));
                store.save();
                pushAll();
                if (v.optBoolean("value", true)) update.startup();
                break;
            case "langAdd":
            case "langRemove":
            case "langMove":
            case "trAdd":
            case "trRemove":
            case "trTarget":
                if (store.languageCommand(v.optString("cmd", ""), v.optString("code", ""), v.optString("list", ""),
                        v.optString("how", ""))) {
                    store.save();
                    refreshWebScripts();
                    pushAll();
                }
                break;
            default: {
                // Passwords, addresses and the Autofill page first; then sign-in, backup and restore.
                Object parsed = MiniJson.parse(data);
                if (parsed instanceof java.util.Map && autofill.page(t, v.optString("cmd", ""), (java.util.Map<?, ?>) parsed)) break;
                backup.handle(t, v); // anything else is ignored
                break;
            }
        }
    }

    private void saveSitePerms(SitePerms sp) {
        Store.put(store.settings(), "site_perms", sp.toJson());
        store.save();
        pushAll();
    }

    /** Android's own page for this app's notifications (the same page Chrome's Notifications row opens). */
    private void openNotificationSettings() {
        Intent i = new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS);
        i.putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName());
        try {
            startActivity(i);
        } catch (RuntimeException e) {
            openAppSettings();
        }
    }

    /** Android's page for this app: where its permissions (location, camera, microphone) can be changed. */
    private void openAppSettings() {
        Intent i = new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", getPackageName(), null));
        try {
            startActivity(i);
        } catch (RuntimeException e) {
            toast("Open your phone's Settings, then Apps, then RM Browser.");
        }
    }

    private void setSetting(JSONObject v) {
        String key = v.optString("key", "");
        Object raw = v.opt("value");
        boolean flag = raw instanceof Boolean && (Boolean) raw;
        String text = raw instanceof String ? ((String) raw).trim() : "";
        JSONObject st = store.settings();
        switch (key) {
            case "theme":
                if (oneOf(text, "System", "Light", "Dark")) Store.put(st, key, text);
                break;
            case "engine":
                if (oneOf(text, "Google", "DuckDuckGo", "Bing", "Ecosia")) Store.put(st, key, text);
                break;
            case "bookmarks_bar":
                if (oneOf(text, "always", "newtab", "never")) Store.put(st, key, text);
                break;
            case "https_only":
            case "block_trackers":
            case "block_ads":
            case "block_popups":
            case "hide_cookie_popups":
            case "dark_pages":
            case "show_home":
            case "show_sync_button":
            case "show_tab_search":
            case "vertical_tabs":
            case "ctrl_tab_recent":
            case "hover_cards":
            case "offer_save_passwords":
            case "autofill_passwords":
            case "autofill_addresses":
            case "spell_check":
            case "use_translate":
                Store.put(st, key, flag);
                break;
            case "home_url":
                Store.put(st, key, text);
                break;
            // Site settings: what sites may do by default, and for new tabs.
            case "perm_location":
            case "perm_camera":
            case "perm_microphone":
                if (oneOf(text, "ask", "block")) Store.put(st, key, text);
                break;
            case "cookies_3p":
                if (oneOf(text, "allow", "incognito", "block")) Store.put(st, key, text);
                break;
            case "desktop_default":
            case "suggest_search":
                Store.put(st, key, flag);
                break;
            case "page_zoom": {
                int z = 100;
                try {
                    z = Integer.parseInt(text);
                } catch (NumberFormatException e) {
                    z = 100;
                }
                Store.put(st, key, Math.max(25, Math.min(300, z)));
                break;
            }
            default:
                break;
        }
        store.save();
        settingsChanged(oneOf(key, "block_trackers", "block_ads", "block_popups", "hide_cookie_popups", "dark_pages"));
    }

    /** After settings changed (by the person, or by a restored backup): apply them to what is on screen. */
    private void settingsChanged(boolean addons) {
        refreshAddons();
        if (addons) markAddonsStale();
        for (Tab t : tabs) {
            if (t.view == null) continue;
            t.view.getSettings().setTextZoom(store.zoom());
            applyCookies(t.view, t);
        }
        applyTheme();
        refreshBar();
        refreshWebScripts();
        pushAll();
    }

    /**
     * Shows the Microsoft sign-in page in the phone's web browser. If RM Browser is itself the default browser the link would
     * open in RM Browser again (the way that failed on a computer), so another browser is chosen when there is one.
     */
    private void openSignIn(String url) {
        Intent i = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
        try {
            ResolveInfo def = getPackageManager().resolveActivity(i, PackageManager.MATCH_DEFAULT_ONLY);
            if (def != null && def.activityInfo != null && getPackageName().equals(def.activityInfo.packageName)) {
                for (ResolveInfo r : getPackageManager().queryIntentActivities(i, 0)) {
                    if (r.activityInfo != null && !getPackageName().equals(r.activityInfo.packageName)) {
                        i.setPackage(r.activityInfo.packageName);
                        break;
                    }
                }
            }
        } catch (RuntimeException e) {
            // keep the plain intent
        }
        startActivity(i);
    }
}
