// Jace Social moved from jace-social.vercel.app to social.jace.company (December 2026). Each address keeps
// its own browser storage, so moving would sign everyone out. This runs first on every page (app/layout.tsx):
//  - on the old address: pack Jace Social's saved data (sign-ins, accounts, settings) into the #fragment
//    (never sent to a server, like Jace sign-in's answer) and go to the same page on the new address;
//  - on the new address: unpack it into this address's storage, then tidy the address bar.
// Desktop apps before 1.0.24 stay on the old address (they only allow that one); 1.0.24 opens the old
// address once so its sign-in comes along. The API keeps working on both addresses.
export const NEW_HOST = "social.jace.company";
export const OLD_HOST = "jace-social.vercel.app";

export const MOVE_SCRIPT = `(function () {
  try {
    var KEY = "jace_move=";
    if (location.hostname === ${JSON.stringify(OLD_HOST)}) {
      var m = /JaceSocialDesktop\\/(\\d+)\\.(\\d+)\\.(\\d+)/.exec(navigator.userAgent);
      if (m && (+m[1] * 1e6 + +m[2] * 1e3 + +m[3]) < 1000024) return;   // an older desktop app: stay
      var data = {};
      for (var i = 0; i < localStorage.length; i++) {
        var k = localStorage.key(i);
        if (k && k.indexOf("jace_social") === 0) data[k] = localStorage.getItem(k);
      }
      var packed = btoa(unescape(encodeURIComponent(JSON.stringify(data)))).replace(/\\+/g, "-").replace(/\\//g, "_").replace(/=+$/, "");
      var hash = location.hash.replace(/^#/, "");
      location.replace("https://${NEW_HOST}" + location.pathname + location.search + "#" + KEY + packed + (hash ? "&" + hash : ""));
      return;
    }
    var h = location.hash.replace(/^#/, "");
    if (h.indexOf(KEY) !== 0) return;
    var rest = h.slice(KEY.length), amp = rest.indexOf("&");
    var packed2 = amp < 0 ? rest : rest.slice(0, amp), keep = amp < 0 ? "" : rest.slice(amp + 1);
    var json = decodeURIComponent(escape(atob(packed2.replace(/-/g, "+").replace(/_/g, "/"))));
    var moved = JSON.parse(json);
    for (var key in moved) {
      if (key.indexOf("jace_social") === 0 && typeof moved[key] === "string" && !localStorage.getItem(key)) localStorage.setItem(key, moved[key]);
    }
    history.replaceState(null, "", location.pathname + location.search + (keep ? "#" + keep : ""));
  } catch (e) { /* private window or no storage: you just sign in again */ }
})();`;
