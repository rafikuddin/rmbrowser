// Runs in every tab, before the page's own scripts. It does three small jobs for the password manager and for
// saved addresses, and never holds a saved password itself:
//   1. tells the browser when a login field or an address field gets focus (the browser then shows its own list of
//      suggestions, outside the page, so the page cannot click it or read it),
//   2. tells the browser what was typed when a login form is sent, so the browser can offer to save it,
//   3. fills the fields when the browser, after the person clicked a suggestion in that list, asks it to.
// Messages go out as  rmpw:{json}  and the browser reads which page sent them from the message itself.
(function () {
  'use strict';
  if (window.top !== window || window.__rmAutofillOn) return;
  var h = location.hostname;
  var secure = location.protocol === 'https:' ||
    (location.protocol === 'http:' && (h === 'localhost' || h === '127.0.0.1' || /\.localhost$/.test(h)));
  // The browser's own pages (http://app.localhost on Windows) have no logins.
  if (!secure || /^(app|rmpdf)\.localhost$/.test(h)) return;

  // The phone app lends the script its own channel (`__rmChannel`); the computer versions have window.ipc.
  var ipc = (typeof __rmChannel === 'object' && __rmChannel) || window.ipc;
  var rawPost = ipc && ipc.postMessage ? ipc.postMessage.bind(ipc) : null;
  var send = function (o) { try { if (rawPost) rawPost('rmpw:' + JSON.stringify(o)); } catch (e) {} };
  // The page's own scripts run later. What is needed from the page is taken now, so they cannot change it.
  var inputProto = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value');
  var setValue = inputProto && inputProto.set;
  var areaProto = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value');
  var setArea = areaProto && areaProto.set;
  var all = function (sel, root) { return Array.prototype.slice.call((root || document).querySelectorAll(sel)); };

  function visible(el) {
    if (!el || el.disabled || el.readOnly) return false;
    var r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return false;
    var s = getComputedStyle(el);
    return s.visibility !== 'hidden' && s.display !== 'none';
  }
  var tokens = function (el) {
    return (el.getAttribute('autocomplete') || '').toLowerCase().split(/\s+/).filter(Boolean);
  };
  var lastToken = function (el) { var t = tokens(el); return t.length ? t[t.length - 1] : ''; };

  // ---- login fields
  function passwordFields(scope) {
    return all('input[type=password]', scope).filter(visible);
  }
  // The user name field of a password field: the closest text, email or phone field before it in the same form.
  function usernameFor(pw) {
    var scope = pw.form || document;
    var best = null;
    all('input', scope).forEach(function (el) {
      if (el === pw || !visible(el)) return;
      var t = (el.getAttribute('type') || 'text').toLowerCase();
      if (t !== 'text' && t !== 'email' && t !== 'tel') return;
      if (el.compareDocumentPosition(pw) & Node.DOCUMENT_POSITION_FOLLOWING) best = el;
    });
    return best;
  }
  function loginKind(el) {
    var t = (el.getAttribute('type') || 'text').toLowerCase();
    if (t === 'password') return lastToken(el) === 'new-password' ? null : 'login';
    if (t !== 'text' && t !== 'email' && t !== 'tel') return null;
    var scope = el.form || document;
    var pws = passwordFields(scope);
    for (var i = 0; i < pws.length; i++) {
      if (lastToken(pws[i]) !== 'new-password' && usernameFor(pws[i]) === el) return 'login';
    }
    return null;
  }

  // ---- address fields (only fields that say what they are, with the autocomplete attribute)
  var ADDR = {
    'name': 'name', 'given-name': 'given', 'family-name': 'family', 'organization': 'org',
    'street-address': 'street', 'address-line1': 'street', 'address-level2': 'city', 'address-level1': 'state',
    'postal-code': 'postal', 'country': 'country', 'country-name': 'country',
    'tel': 'phone', 'tel-national': 'phone', 'email': 'email'
  };
  function addrKind(el) {
    var t = (el.getAttribute('type') || 'text').toLowerCase();
    if (t === 'password' || t === 'hidden' || t === 'checkbox' || t === 'radio') return null;
    return ADDR[lastToken(el)] ? 'addr' : null;
  }

  var last = null;
  var lastSent = 0;
  document.addEventListener('focusin', function (e) {
    var el = e.target;
    if (!(el instanceof HTMLInputElement) || !visible(el)) return;
    var kind = loginKind(el) || addrKind(el);
    if (!kind) return;
    last = { el: el, kind: kind };
    // A field the page focused by itself (autofocus) does not open the list: the person has to have used the page.
    if (navigator.userActivation && !navigator.userActivation.hasBeenActive) return;
    var now = Date.now();
    if (now - lastSent < 250) return;
    lastSent = now;
    var r = el.getBoundingClientRect();
    send({ t: 'focus', k: kind, r: [r.left, r.top, r.width, r.height] });
  }, true);

  // The person types: the list of suggestions is not needed any more.
  document.addEventListener('input', function (e) {
    var el = e.target;
    if (el instanceof HTMLInputElement && last && el === last.el && e.isTrusted) send({ t: 'hide' });
    if (el instanceof HTMLInputElement && e.isTrusted) {
      var tk = lastToken(el), ty = (el.getAttribute('type') || '').toLowerCase();
      if ((tk === 'username' || tk === 'email' || ty === 'email') && el.value) {
        try { sessionStorage.setItem('__rmu', el.value.slice(0, 200)); } catch (x) {}
      }
    }
  }, true);
  document.addEventListener('keydown', function (e) {
    if (e.key === 'Escape') send({ t: 'hide' });
    if (e.key === 'Enter' && e.target instanceof HTMLInputElement && e.target.type === 'password') {
      capture(e.target.form || document);
    }
  }, true);

  // ---- offering to save
  var lastCred = '', lastCredAt = 0;
  function capture(scope) {
    var pws = all('input[type=password]', scope).filter(function (p) { return p.value; });
    if (!pws.length) return;
    // Sign-up forms ask twice, and a change of password asks for the old one first.
    var pw = pws.length >= 3 ? pws[1] : pws[0];
    var uf = usernameFor(pw);
    var user = uf ? uf.value : '';
    if (!user) { try { user = sessionStorage.getItem('__rmu') || ''; } catch (x) {} }
    var key = user + '\u0000' + pw.value, now = Date.now();
    if (key === lastCred && now - lastCredAt < 2000) return;
    lastCred = key; lastCredAt = now;
    send({ t: 'cred', u: user, p: pw.value });
    // A page that does not load a new page after the login: look again in a moment.
    setTimeout(loaded, 2000);
  }
  document.addEventListener('submit', function (e) {
    if (e.target instanceof HTMLFormElement) capture(e.target);
  }, true);
  var GO = /(log|sign)[\s-]?(in|on)|continue|next|submit|register|sign[\s-]?up|create|save|update|change/i;
  var NOT = /show|hide|reveal|visible|forgot/i;
  document.addEventListener('click', function (e) {
    var b = e.target && e.target.closest ? e.target.closest('button, input[type=submit], [role=button]') : null;
    if (!b) return;
    var label = (b.getAttribute('aria-label') || b.value || b.textContent || '').slice(0, 60);
    var submit = (b.tagName === 'BUTTON' && (b.getAttribute('type') || 'submit') === 'submit') || (b.tagName === 'INPUT' && b.type === 'submit');
    if (NOT.test(label)) return;
    if (submit || GO.test(label)) capture(b.form || document);
  }, true);

  // Tells the browser whether this page still has a password field (a login that worked usually leaves none).
  function loaded() { send({ t: 'loaded', pw: passwordFields(document).length > 0 }); }
  var start = function () { setTimeout(loaded, 600); };
  if (document.readyState === 'complete') start(); else window.addEventListener('load', start);

  // ---- filling (only the browser calls these, after a click on its own list)
  function put(el, v) {
    var set = el instanceof HTMLTextAreaElement ? setArea : setValue;
    if (set) set.call(el, v); else el.value = v;
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }
  function define(name, fn) {
    try { Object.defineProperty(window, name, { value: fn, writable: false, configurable: false, enumerable: false }); } catch (e) {}
  }
  define('__rmFillLogin', function (origin, user, pass) {
    if (origin !== location.origin) return false;
    var scope = (last && last.el && last.el.isConnected && last.el.form) || document;
    var pws = passwordFields(scope).filter(function (p) { return lastToken(p) !== 'new-password'; });
    if (!pws.length && scope !== document) pws = passwordFields(document);
    if (!pws.length) return false;
    var pw = last && last.el && pws.indexOf(last.el) >= 0 ? last.el : pws[0];
    var uf = usernameFor(pw);
    if (uf && user) put(uf, user);
    put(pw, pass);
    return true;
  });
  define('__rmFillAddr', function (origin, a) {
    if (origin !== location.origin || !a) return false;
    var scope = (last && last.el && last.el.isConnected && last.el.form) || document;
    var n = 0;
    all('input, textarea, select', scope).forEach(function (el) {
      var key = ADDR[lastToken(el)];
      if (!key || !visible(el)) return;
      var v;
      var parts = String(a.name || '').split(/\s+/).filter(Boolean);
      if (key === 'given') v = parts[0] || '';
      else if (key === 'family') v = parts.slice(1).join(' ');
      else v = a[key] || '';
      if (!v) return;
      if (el.tagName === 'SELECT') {
        var want = String(v).toLowerCase();
        for (var i = 0; i < el.options.length; i++) {
          var o = el.options[i];
          if (o.value.toLowerCase() === want || o.text.trim().toLowerCase() === want) {
            el.value = o.value;
            el.dispatchEvent(new Event('change', { bubbles: true }));
            n++;
            break;
          }
        }
      } else {
        put(el, v);
        n++;
      }
    });
    return n > 0;
  });
  define('__rmAutofillOn', true);
})();
