package app.rmbrowser.phone;

import android.graphics.Bitmap;
import android.webkit.ServiceWorkerClient;
import android.webkit.ServiceWorkerController;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import java.io.ByteArrayInputStream;
import java.util.Locale;
import java.util.Map;

/**
 * The ad blocker in the web view itself: every request a page makes is asked about before it is sent, and a blocked one
 * gets an empty answer. The browser (Rust, adblock.rs) decides.
 *
 * wry has its own WebViewClient; it is wrapped, and everything that is not blocked is passed on to it.
 */
final class AdBlock extends WebViewClient {
    private final WebViewClient inner;
    /** Where the tab is: requests arrive on other threads, which may not ask the view. */
    private volatile String page = "";

    private static native boolean blocked(String address, String page, boolean navigation, boolean byItself);

    private AdBlock(WebViewClient inner) {
        this.inner = inner;
    }

    static void attach(WebView view) {
        final AdBlock blocker = new AdBlock(view.getWebViewClient());
        String now = view.getUrl();
        if (now != null) blocker.page = now;
        view.setWebViewClient(blocker);
        // A site's service worker makes requests of its own, which the view's client never hears of.
        ServiceWorkerController.getInstance().setServiceWorkerClient(new ServiceWorkerClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(WebResourceRequest request) {
                return blocker.answer(request);
            }
        });
    }

    /** The empty answer for a blocked request, or null to let it through. */
    private WebResourceResponse answer(WebResourceRequest request) {
        String address = request.getUrl().toString();
        if (!blocked(address, page, false, false)) return null;
        Map<String, String> headers = request.getRequestHeaders();
        String wants = headers == null ? null : headers.get("Accept");
        String path = request.getUrl().getPath();
        path = path == null ? "" : path.toLowerCase(Locale.ROOT);
        String type = "text/plain";
        if (path.endsWith(".js") || path.contains("/js/")) type = "application/javascript";
        else if (path.endsWith(".css")) type = "text/css";
        else if (wants != null && wants.startsWith("image/")) type = "image/gif";
        else if (wants != null && wants.startsWith("text/html")) type = "text/html";
        return new WebResourceResponse(type, "utf-8", new ByteArrayInputStream(new byte[0]));
    }

    @Override
    public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
        // The page itself is never emptied here (see shouldOverrideUrlLoading): only what it asks for.
        if (request.isForMainFrame()) {
            page = request.getUrl().toString();
        } else {
            WebResourceResponse empty = answer(request);
            if (empty != null) return empty;
        }
        return inner.shouldInterceptRequest(view, request);
    }

    @Override
    public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
        // Only a page going somewhere comes here, not an address the person typed.
        boolean byItself = !request.hasGesture() && !request.isRedirect();
        if (request.isForMainFrame() && blocked(request.getUrl().toString(), page, true, byItself)) return true;
        return inner.shouldOverrideUrlLoading(view, request);
    }

    @Override
    public void onPageStarted(WebView view, String url, Bitmap favicon) {
        page = url;
        inner.onPageStarted(view, url, favicon);
    }

    @Override
    public void onPageFinished(WebView view, String url) {
        inner.onPageFinished(view, url);
    }

    @Override
    public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
        inner.onReceivedError(view, request, error);
    }
}
