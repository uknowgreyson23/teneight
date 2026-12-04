/* TenEight CAD link for Spillman CAD 6.3.
 *
 * TenEight.exe serves this script (http://127.0.0.1:8190/teneight-cad-link.js) and
 * tools/Link-SpillmanCAD.ps1 adds it to the CAD's pages. In the CAD it:
 *
 *  - logs your unit on when you go on duty in GTA VI and off when you go off duty, and keeps its
 *    position on the CAD map up to date;
 *  - opens a TRAFFIC STOP when you pull a car over, and a SUSPICIOUS call when you stop someone
 *    on foot, with you on scene, and writes what happens into them as comments (the ID check,
 *    the citation and its number, a runner, a tackle, the cuffs, the back seat, backup);
 *  - closes them with the right disposition (CIT, WARN, ARR, ADV) when the stop ends;
 *  - sets your waypoint in the game when a call with a location is dispatched to your unit;
 *  - shows Vice City on the CAD's maps: game positions are placed on Miami (Leonida is
 *    Florida), and with a Vice City map image exported from your game (see README.txt) the map
 *    itself is replaced by it.
 *
 * Everything goes through the CAD's own actions (/__action), the same ones its windows use. If
 * TenEight isn't running, nothing happens and the CAD works as before.
 */
(function () {
  'use strict';
  if (window.__teneightCadLink) return;
  window.__teneightCadLink = true;

  var LINK = 'http://127.0.0.1:8190';
  // Where game position 0,0 sits on the real map: downtown Miami.
  var LAT0 = 25.7743, LON0 = -80.1937, M_LAT = 111320, M_LON = 111320 * Math.cos(LAT0 * Math.PI / 180);
  var store = window.localStorage;
  var mapInfo = null;

  function toLatLon(x, y) { return { lat: LAT0 + y / M_LAT, lon: LON0 + x / M_LON }; }
  function toGame(lat, lon) { return { x: (lon - LON0) * M_LON, y: (lat - LAT0) * M_LAT }; }
  function grid(x, y) { return 'GRID ' + Math.round(x) + ' / ' + Math.round(y); }
  function get(k, d) { try { var v = store.getItem('teneight.cad.' + k); return v == null ? d : JSON.parse(v); } catch (_) { return d; } }
  function put(k, v) { try { store.setItem('teneight.cad.' + k, JSON.stringify(v)); } catch (_) {} }
  function link(path, body) {
    return fetch(LINK + path, body ? { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) } : { cache: 'no-store' })
      .then(function (r) { if (!r.ok) throw new Error('HTTP ' + r.status); return r.json(); });
  }
  function act(name, args) {
    return fetch('/__action', { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name: name, args: args || {} }) })
      .then(function (r) { return r.json(); }).catch(function (e) { return { ok: false, message: e.message }; });
  }
  function log(t) { try { console.log('[TenEight] ' + t); } catch (_) {} }

  // ------------------------------------------------------------------------------- the maps
  // Wraps the map libraries as they load, so every map the CAD opens gets Vice City.
  function trap(name, wrap) {
    var cur = window[name];
    if (cur) { try { wrap(cur); } catch (e) { log(e.message); } return; }
    try {
      Object.defineProperty(window, name, {
        configurable: true, enumerable: true,
        get: function () { return cur; },
        set: function (v) { cur = v; try { if (v) wrap(v); } catch (e) { log(e.message); } }
      });
    } catch (_) {}
  }
  function imageCorners() {
    var w = mapInfo && mapInfo.world; if (!w || w.length !== 4) return null;
    var tl = toLatLon(w[0], w[3]), br = toLatLon(w[2], w[1]);
    return { tl: tl, br: br };
  }
  trap('maplibregl', function (lib) {
    if (!lib.Map || lib.Map.__teneight) return;
    var Orig = lib.Map;
    var Wrapped = function (opts) {
      var m = new Orig(opts);
      try { m.on('load', function () { viceCityMaplibre(m); }); } catch (_) {}
      return m;
    };
    Wrapped.prototype = Orig.prototype; Wrapped.__teneight = true;
    lib.Map = Wrapped;
  });
  trap('L', function (L) {
    if (!L.map || L.map.__teneight) return;
    var orig = L.map;
    L.map = function () { var m = orig.apply(this, arguments); try { viceCityLeaflet(L, m); } catch (_) {} return m; };
    L.map.__teneight = true;
  });
  function viceCityMaplibre(m) {
    var c = imageCorners(); if (!c || !mapInfo.image || m.getSource('teneight-vc')) return;
    m.addSource('teneight-vc', { type: 'image', url: LINK + '/map.png', coordinates: [[c.tl.lon, c.tl.lat], [c.br.lon, c.tl.lat], [c.br.lon, c.br.lat], [c.tl.lon, c.br.lat]] });
    // Over the base map, under everything the CAD draws (units, calls).
    var layers = (m.getStyle().layers || []), before = null;
    for (var i = 0; i < layers.length; i++) { if (layers[i].type === 'symbol' || layers[i].type === 'circle') { before = layers[i].id; break; } }
    m.addLayer({ id: 'teneight-vc', type: 'raster', source: 'teneight-vc', paint: { 'raster-opacity': 1 } }, before || undefined);
  }
  function viceCityLeaflet(L, m) {
    var c = imageCorners(); if (!c || !mapInfo.image) return;
    L.imageOverlay(LINK + '/map.png', [[c.br.lat, c.tl.lon], [c.tl.lat, c.br.lon]], { opacity: 1, interactive: false }).addTo(m);
  }

  // ------------------------------------------------------------------------- one window syncs
  // The CAD opens several windows; one of them (whoever holds the lock) talks to the game.
  var me = Math.random().toString(36).slice(2);
  function leader() {
    var l = get('leader', null), t = Date.now();
    if (!l || l.id === me || t - l.t > 6000) { put('leader', { id: me, t: t }); return true; }
    return false;
  }

  var unit = null, onDuty = false, last = null, busy = false;

  function comment(id, text) { if (id) return act('cad_comment', { id: id, text: text }); return Promise.resolve(); }
  function open(kind, type, text, e) {
    var p = toLatLon(e.x, e.y);
    return act('cad_create', {
      type: type, address: grid(e.x, e.y), city: 'VICE CITY', state: 'LE', zone: 'VICE CITY', source: 'Officer',
      comment: text, lat: p.lat, lon: p.lon, units: [unit]
    }).then(function (r) {
      var id = r && r.incident && r.incident.id;
      if (id) { put(kind, id); return act('cad_unit_status', { units: [unit], status: 'OS', inc: id }).then(function () { return id; }); }
      log('could not open a call: ' + (r && r.message));
      return null;
    });
  }
  function close(kind, code, text) {
    var id = get(kind, null); if (!id) return Promise.resolve();
    put(kind, null);
    return act('cad_dispose', { id: id, code: code, comment: text }).then(function () { return act('cad_unit_status', { units: [unit], status: 'AV' }); });
  }
  function active() { return get('stop', null) || get('ped', null); }

  // One thing that happened in the game.
  function handle(e) {
    var a = e.args || [];
    switch (e.kind) {
      case 'on_duty': return logon();
      case 'off_duty': onDuty = false; return act('cad_logoff', { unit: unit });
      case 'pulled_over': return open('stop', 'TSTOP', 'Traffic stop: ' + (a[0] || 'violation') + '. Stopped at ' + e.clock + '.', e);
      case 'stop_fled': return comment(get('stop', null), 'Vehicle failed to stop and fled.');
      case 'stop_ended':
        var ticket = a[0] === 'ticket', number = a[2] || '';
        var text = ticket ? 'Citation ' + number + ' issued' + (+a[1] ? ', $' + a[1] : ', court date') + '.' : 'Written warning ' + number + ' issued.';
        // Closing the call writes the text into it as well.
        return close('stop', ticket ? 'CIT' : 'WARN', text);
      case 'id_checked':
        var line = 'ID: ' + (a[0] || '?') + ', license ' + (a[1] || '?') + (a[2] ? '. ACTIVE WARRANT: ' + a[2] : '. No warrants') + '.';
        var id = active();
        return id ? comment(id, line) : open('ped', 'SUSP', 'Subject contact. ' + line, e);
      case 'stopped': return get('ped', null) || get('stop', null) ? Promise.resolve() : open('ped', 'SUSP', 'Subject stopped on foot.', e);
      case 'ran': return comment(active(), 'Subject fled on foot.');
      case 'tackled': put('arrest', true); return comment(active(), 'Subject tackled and taken into custody.');
      case 'detained': put('arrest', true); return comment(active(), 'Subject handcuffed and detained.');
      case 'in_car': return comment(active(), 'Subject placed in the back of the patrol vehicle.');
      case 'released':
        var arrested = get('arrest', false); put('arrest', false);
        return get('ped', null) ? close('ped', arrested ? 'ARR' : 'ADV', 'Subject released.') : comment(active(), 'Subject released.');
      case 'backup': return comment(active(), 'Backup requested: ' + (a[0] || '2') + ' units responding.');
    }
    return Promise.resolve();
  }

  function logon() {
    onDuty = true;
    return act('cad_logon', { unit: unit, name: last && last.officer || '', vehicle: 'PATROL', agency: 'VCPD' });
  }

  // A call dispatched to you in the CAD: the waypoint goes to its location in the game.
  function followDispatch() {
    return act('cad_state', { me: unit }).then(function (s) {
      if (!s || !s.ok || !s.units) return;
      var mine = null;
      for (var i = 0; i < s.units.length; i++) if (s.units[i].unit === unit) mine = s.units[i];
      if (!mine || !mine.inc || mine.inc === get('routed', null)) return;
      var inc = null;
      for (var j = 0; j < (s.incidents || []).length; j++) if (s.incidents[j].id === mine.inc) inc = s.incidents[j];
      // Calls you opened from the game are where you already are.
      if (!inc || inc.lat == null || inc.lon == null || inc.id === get('stop', null) || inc.id === get('ped', null)) { put('routed', mine.inc); return; }
      put('routed', mine.inc);
      var g = toGame(inc.lat, inc.lon);
      return link('/command', { cmd: 'waypoint', x: g.x, y: g.y }).then(function () {
        return link('/command', { cmd: 'notify', text: (inc.typeName || inc.type || 'Call') + ' at ' + (inc.address || 'the waypoint') });
      });
    });
  }

  function sync() {
    if (busy || !leader()) return;
    busy = true;
    link('/live').then(function (r) {
      if (!r.connected || !r.live) return;
      last = r.live; unit = (last.unit || '1-ADAM-12').toUpperCase();
      var work = Promise.resolve();
      if (last.onDuty && !onDuty) work = logon();
      if (!last.onDuty && onDuty) { onDuty = false; work = act('cad_logoff', { unit: unit }); }
      if (!last.onDuty) return work;
      var p = toLatLon(last.x, last.y);
      return work.then(function () {
        return act('cad_unit_update', { units: [unit], fields: { lat: p.lat, lon: p.lon, location: grid(last.x, last.y), heading: last.heading, speed: Math.round(last.speed * 2.237), fixAt: Math.floor(Date.now() / 1000) } });
      }).then(function () { return link('/events'); }).then(function (ev) {
        var list = (ev && ev.events) || [], seen = get('seq', 0), top = list.length ? list[list.length - 1].seq : 0;
        if (top < seen) seen = 0; // the game was started again
        var chain = Promise.resolve();
        list.forEach(function (e) {
          if (e.seq <= seen) return;
          chain = chain.then(function () { return handle(e); }).catch(function (x) { log(e.kind + ': ' + x.message); }).then(function () { put('seq', e.seq); });
        });
        return chain;
      }).then(followDispatch);
    }).catch(function () { /* TenEight isn't running: nothing to do */ }).then(function () { busy = false; });
  }

  link('/map.json').then(function (m) { mapInfo = m; }).catch(function () {});
  // Only pages that reach the CAD's own server sync (not the library or the phone pages).
  if (/^https?:$/.test(location.protocol)) { setInterval(sync, 2000); setTimeout(sync, 800); }
})();
