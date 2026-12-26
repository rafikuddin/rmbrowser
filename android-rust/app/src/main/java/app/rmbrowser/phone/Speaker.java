package app.rmbrowser.phone;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;

import java.util.Locale;

/**
 * "Listen to this page": the phone's own text-to-speech voice. The web view of Android has none (no speechSynthesis), so
 * the pieces of the page are said here, one at a time, and the browser is told when each one has ended.
 * Everything runs on the main thread.
 */
final class Speaker {
    private final Context context;
    private final Bridge bridge;
    private final Handler main = new Handler(Looper.getMainLooper());
    private TextToSpeech voice;
    private boolean ready;
    /** What was asked for while the voice was still starting. */
    private Runnable waiting;

    Speaker(Context context, Bridge bridge) {
        this.context = context;
        this.bridge = bridge;
    }

    /** Says one piece. {@code id} comes back with the answer. */
    void say(long id, String text, String lang) {
        waiting = () -> speak(id, text, lang);
        if (voice == null) {
            start(id);
        } else if (ready) {
            go();
        }
    }

    void stop() {
        waiting = null;
        if (voice != null && ready) voice.stop();
    }

    void close() {
        waiting = null;
        ready = false;
        if (voice != null) {
            voice.shutdown();
            voice = null;
        }
    }

    private void start(long id) {
        voice = new TextToSpeech(context, status -> main.post(() -> {
            if (voice == null) return;
            if (status != TextToSpeech.SUCCESS) {
                close(); // the next try starts afresh
                answer(id, "failed");
                return;
            }
            voice.setOnUtteranceProgressListener(new UtteranceProgressListener() {
                @Override
                public void onStart(String utterance) {
                }

                @Override
                public void onDone(String utterance) {
                    report(utterance, "done");
                }

                @Override
                public void onError(String utterance) {
                    report(utterance, "failed");
                }
            });
            ready = true;
            go();
        }));
    }

    private void go() {
        Runnable next = waiting;
        waiting = null;
        if (next != null) next.run();
    }

    private void speak(long id, String text, String lang) {
        Locale locale = lang.isEmpty() ? Locale.getDefault() : Locale.forLanguageTag(lang);
        int has = voice.setLanguage(locale);
        if (has == TextToSpeech.LANG_MISSING_DATA || has == TextToSpeech.LANG_NOT_SUPPORTED) {
            answer(id, "novoice");
            return;
        }
        if (voice.speak(text, TextToSpeech.QUEUE_FLUSH, null, Long.toString(id)) != TextToSpeech.SUCCESS) {
            answer(id, "failed");
        }
    }

    /** The voice calls on a thread of its own. */
    private void report(String utterance, String result) {
        main.post(() -> {
            try {
                answer(Long.parseLong(utterance), result);
            } catch (NumberFormatException e) {
                // not one of ours
            }
        });
    }

    private void answer(long id, String result) {
        bridge.send(Bridge.msg("spoken", "id", id, "result", result));
    }
}
