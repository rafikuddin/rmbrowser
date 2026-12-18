package app.rmbrowser;

import java.util.List;

/**
 * The script that runs at the start of every web page of the phone app: the password and address helper (ui/autofill.js)
 * and the language helper (ui/lang.js). Both were written for the computer versions, where the browser gives pages a
 * window.ipc. A phone gives them the web view's "rmweb" object instead, so this wrapper lends them an ipc for the moment
 * they start, then takes it away again. The scripts keep what they need; the page never sees the loan, because nothing
 * of the page runs while the wrapper does.
 */
final class WebScript {
    private WebScript() {}

    /** The name of the object the web view gives to pages (see MainActivity.installWebChannel). */
    static final String CHANNEL = "rmweb";

    /**
     * @param autofill the text of ui/autofill.js, or "" for none
     * @param lang     the text of ui/lang.js
     * @param langs    the languages websites should be told, or null to leave the phone's own alone
     * @param spell    false when spell check is switched off
     * @param offer    true when pages should report their language (Google Translate is on)
     */
    static String build(String autofill, String lang, List<String> langs, boolean spell, boolean offer) {
        StringBuilder b = new StringBuilder(autofill.length() + lang.length() + 900);
        b.append("(function(){\n")
                .append("var host=''; try{ host=String(location.hostname||'').toLowerCase(); if(window.top!==window) return; }catch(e){ return; }\n")
                // The browser's own pages have their own ipc: never touch it.
                .append("if(host==='app.localhost') return;\n")
                .append("var L; try{ L=window.").append(CHANNEL).append("; }catch(e){}\n")
                .append("if(!L||typeof L.postMessage!=='function') return;\n")
                .append("var post=L.postMessage.bind(L);\n")
                .append("var had=Object.getOwnPropertyDescriptor(window,'ipc');\n")
                .append("try{\n")
                .append("Object.defineProperty(window,'ipc',{configurable:true,writable:true,value:{postMessage:function(m){post(m);}}});\n");
        b.append("window.__RM_LANG={langs:");
        if (langs == null || langs.isEmpty()) {
            b.append("null");
        } else {
            b.append('[');
            for (int i = 0; i < langs.size(); i++) {
                if (i > 0) b.append(',');
                b.append(PageTranslate.quote(langs.get(i)));
            }
            b.append(']');
        }
        b.append(",spell:").append(spell).append(",tr:").append(offer).append("};\n");
        b.append(lang).append("\n;delete window.__RM_LANG;\n");
        if (!autofill.isEmpty()) b.append(autofill).append("\n;\n");
        b.append("}finally{\n")
                .append("try{ delete window.ipc; }catch(e){}\n")
                .append("if(had){ try{ Object.defineProperty(window,'ipc',had); }catch(e){} }\n")
                .append("}\n")
                .append("})();\n");
        return b.toString();
    }
}
