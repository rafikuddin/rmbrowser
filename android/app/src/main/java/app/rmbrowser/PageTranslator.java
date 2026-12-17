package app.rmbrowser;

import android.webkit.ValueCallback;

import java.util.List;
import java.util.concurrent.Executor;

/**
 * Translates the page of one tab, in place, with Google Translate.
 *
 * The page script (ui/pagetr.js) finds the text and puts the translation back; this class is the part that talks to
 * Google. It works without giving web pages any way to call the app: the app asks the page for what it has to say
 * (evaluateJavascript, a few times a second) and hands the answers back the same way. So a web page can neither see nor
 * start a translation.
 *
 * Everything here runs on the UI thread except the network calls, which run on the executor and report back through
 * {@link Host#post}. The window and the network are behind small interfaces so a computer can test the steps.
 */
final class PageTranslator {
    interface Host {
        /** Runs a script in the tab's page and gives its answer (JSON text, or null). Does nothing when the page is gone. */
        void run(String js, ValueCallback<String> result);

        /** Runs something on the UI thread after a delay. */
        void post(Runnable r, long delayMs);

        /** False when the tab has no page now or the app is not on screen: asking the page then is pointless. */
        boolean live();

        /** The state shown in the menu changed (translating started, finished, or stopped). */
        void changed();

        /** Tells the person something short. */
        void say(String text);
    }

    private static final long FAST = 250;
    private static final long SLOW = 1200;
    private static final long NETWORK_LIMIT = 40_000;

    private final Host host;
    private final PageTranslate.Fetcher net;
    private final Executor pool;
    private final String script;

    private boolean on;
    private boolean idle;
    /** The run whose polling chain is going (-1 for none). A chain of an older run ends by itself at its next step. */
    private int pollingRun = -1;
    private int run;
    private int pending;
    private int budget;
    private boolean skipped;
    private String source = "auto";
    private String target = "";

    PageTranslator(Host host, PageTranslate.Fetcher net, Executor pool, String script) {
        this.host = host;
        this.net = net;
        this.pool = pool;
        this.script = script;
    }

    /** True from the moment translating starts until the page is shown as it was (or the page is left). */
    boolean isOn() {
        return on;
    }

    /** True while there is still text on its way. */
    boolean isBusy() {
        return on && (!idle || pending > 0);
    }

    String target() {
        return target;
    }

    /** Starts translating the page into a language of {@link PageTranslate#TARGETS} (its list code, like "bn" or "zh-CN"). */
    void start(String code) {
        final String g = PageTranslate.googleCode(code);
        if (g == null) return;
        run++;
        final int mine = run;
        target = code;
        on = true;
        idle = false;
        pending = 0;
        budget = 0;
        skipped = false;
        host.changed();
        host.run(PageTranslate.wrap(script) + PageTranslate.startCall(mine, g), new ValueCallback<String>() {
            @Override
            public void onReceiveValue(String value) {
                if (mine != run || !on) return;
                // The call says "no" when the script is not in the page (a page of the browser's own, or one that refused it).
                if (!"ok".equals(MiniJson.parse(value))) {
                    on = false;
                    host.changed();
                    host.say("This page cannot be translated.");
                    return;
                }
                poll(mine);
            }
        });
    }

    /** Puts the page back the way it was. */
    void restore() {
        if (!on) return;
        run++;
        on = false;
        host.run(PageTranslate.restoreCall(run), null);
        host.changed();
    }

    /** The page was left or the tab closed: forget everything. There is nothing to put back, the page is gone. */
    void stop() {
        if (!on) return;
        run++;
        on = false;
        host.changed();
    }

    /** The app is on screen again: start asking the page again, if a translation is still going. */
    void resume() {
        if (on && pollingRun != run) poll(run);
    }

    private void poll(final int mine) {
        if (pollingRun == mine) return;
        pollingRun = mine;
        tick(mine);
    }

    /** This run's polling ends. (A newer run's chain is not touched.) */
    private void endPolling(int mine) {
        if (pollingRun == mine) pollingRun = -1;
    }

    private void tick(final int mine) {
        if (mine != run || !on || !host.live()) {
            endPolling(mine);
            return;
        }
        host.run(PageTranslate.TAKE, new ValueCallback<String>() {
            @Override
            public void onReceiveValue(String value) {
                if (mine != run || !on) {
                    endPolling(mine);
                    return;
                }
                for (String msg : PageTranslate.messages(value)) handle(mine, msg);
                host.post(new Runnable() {
                    @Override
                    public void run() {
                        tick(mine);
                    }
                }, idle && pending == 0 ? SLOW : FAST);
            }
        });
    }

    private void handle(final int mine, String msg) {
        int kind = PageTranslate.kind(msg);
        if (kind == PageTranslate.MSG_IDLE) {
            boolean first = !idle;
            idle = true;
            if (first) host.changed();
            return;
        }
        if (kind != PageTranslate.MSG_BATCH) return;
        final PageTranslate.Batch b = PageTranslate.parseBatch(msg);
        if (b == null || b.run != mine || skipped) return;
        int chars = PageTranslate.batchChars(b.lines);
        if (budget + chars > PageTranslate.BUDGET_CHARS) {
            // Too much text for one page: what is translated stays, the rest is left.
            skipped = true;
            host.run(PageTranslate.skipCall(mine), null);
            host.say("This page has a lot of text, so only part of it is translated.");
            return;
        }
        budget += chars;
        pending++;
        final String g = PageTranslate.googleCode(target);
        final long deadline = System.currentTimeMillis() + NETWORK_LIMIT;
        pool.execute(new Runnable() {
            @Override
            public void run() {
                List<String> out = null;
                String problem = null;
                try {
                    out = PageTranslate.translateBatch(b.lines, source, g, net, deadline);
                } catch (Exception e) {
                    problem = e.getMessage() == null ? "Translating failed." : e.getMessage();
                }
                final List<String> result = out;
                final String why = problem;
                host.post(new Runnable() {
                    @Override
                    public void run() {
                        finish(mine, b, result, why);
                    }
                }, 0);
            }
        });
    }

    private void finish(int mine, PageTranslate.Batch b, List<String> result, String why) {
        if (mine != run || !on) return;
        pending--;
        if (result == null) {
            // A failed batch ends it all: the page goes back to the way it was, and Google is not asked more.
            on = false;
            host.run(PageTranslate.failCall(mine), null);
            host.changed();
            host.say(why == null ? "Translating failed." : why);
            return;
        }
        host.run(PageTranslate.doneCall(mine, b.id, result), null);
    }
}
