(function (global) {
  'use strict';
  var LONGEST = 120000;

  function random(n) { return global.crypto.getRandomValues(new Uint8Array(n)); }

  function can() {
    var P = global.PublicKeyCredential;
    if (!global.isSecureContext || !P || !P.isUserVerifyingPlatformAuthenticatorAvailable) return Promise.resolve(false);
    return Promise.all([
      P.isUserVerifyingPlatformAuthenticatorAvailable(),
      P.getClientCapabilities ? P.getClientCapabilities() : {}
    ]).then(function (r) { return r[0] === true && r[1]['extension:prf'] !== false; }, function () { return false; });
  }

  function secretOf(credential) {
    var prf = credential.getClientExtensionResults().prf;
    var first = prf && prf.results && prf.results.first;
    if (!first) return null;
    var secret = ArrayBuffer.isView(first) ? new Uint8Array(first.buffer, first.byteOffset, first.byteLength) : new Uint8Array(first);
    return secret.length === 32 ? secret : null;
  }

  function refusal(e) {
    var name = (e && e.name) || '';
    if (name === 'NotAllowedError' || name === 'AbortError' || name === 'TimeoutError') return { refused: 'missed', detail: null };
    return { refused: 'missed', detail: name + ': ' + String((e && e.message) || e) };
  }

  function limited(stop, work) {
    var control = new AbortController();
    function end() { control.abort(); }
    var timer = global.setTimeout(end, LONGEST);
    if (stop) { if (stop.aborted) end(); else stop.addEventListener('abort', end); }
    return Promise.resolve().then(function () { return work(control.signal); }).catch(refusal).then(function (r) {
      global.clearTimeout(timer);
      if (stop) stop.removeEventListener('abort', end);
      return r;
    });
  }

  function get(id, salt, signal) {
    return global.navigator.credentials.get({ signal: signal, publicKey: {
      challenge: random(32),
      allowCredentials: [{ type: 'public-key', id: id, transports: ['internal'] }],
      userVerification: 'required',
      timeout: LONGEST,
      extensions: { prf: { eval: { first: salt } } }
    } }).then(secretOf);
  }

  function make(o) {
    var salt = random(32);
    return limited(o.stop, function (signal) {
      return global.navigator.credentials.create({ signal: signal, publicKey: {
        rp: { name: o.site },
        user: { id: random(32), name: o.label, displayName: o.label },
        challenge: random(32),
        pubKeyCredParams: [{ type: 'public-key', alg: -7 }, { type: 'public-key', alg: -257 }],
        authenticatorSelection: { authenticatorAttachment: 'platform', residentKey: 'required', requireResidentKey: true, userVerification: 'required' },
        attestation: 'none',
        timeout: LONGEST,
        extensions: { prf: { eval: { first: salt } } }
      } }).then(function (c) {
        var id = new Uint8Array(c.rawId), prf = c.getClientExtensionResults().prf;
        if (!prf || !prf.enabled) return { refused: 'no-seal', detail: null };
        return Promise.resolve(secretOf(c) || get(id, salt, signal)).then(function (secret) {
          return secret ? { id: id, salt: salt, secret: secret } : { refused: 'no-seal', detail: null };
        });
      });
    });
  }

  function ask(o) {
    return limited(o.stop, function (signal) {
      return get(o.id, o.salt, signal).then(function (secret) { return secret ? { secret: secret } : { refused: 'no-seal', detail: null }; });
    });
  }

  global.WebUnlock = { can: can, make: make, ask: ask };
})(globalThis);
