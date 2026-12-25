/* Receives data from the browser. Page labels are compared as text. */
function showGuide(label, explanation, reducedMotion) {
  document.getElementById('airspace-visual-guide')?.remove();
  const normal = text => text?.replace(/\s+/g, ' ').trim().toLowerCase() || '';
  const wanted = normal(label);
  let found, partial;
  if (wanted) {
    const candidates = document.querySelectorAll(
      'button, a, label, summary, h1, h2, h3, h4, [role="button"], [role="link"], [aria-label], img[alt], input[placeholder], p, li'
    );
    for (const node of Array.from(candidates).slice(0, 3500)) {
      if (!node.getClientRects().length || getComputedStyle(node).visibility !== 'visible') continue;
      const names = [node.getAttribute('aria-label'), node.getAttribute('alt'),
        node.getAttribute('placeholder'), node.textContent.length < 600 ? node.textContent : ''].map(normal);
      if (names.includes(wanted)) { found = node; break; }
      if (!partial && names.some(name => name.includes(wanted))) partial = node;
    }
  }
  const target = found || partial;
  if (target) target.scrollIntoView({block:'center', inline:'nearest', behavior:'instant'});
  const host = document.createElement('div');
  host.id = 'airspace-visual-guide';
  host.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none';
  const shadow = host.attachShadow({mode:'closed'});
  const style = new CSSStyleSheet();
  style.replaceSync(`
    .guide{position:absolute;display:flex;align-items:center;gap:8px;max-width:min(350px,75vw);border-radius:18px;
      background:#202923;color:#f2f9f1;border:1px solid #aee69b;padding:7px 12px 7px 7px;
      font:500 13px/1.45 system-ui;box-shadow:0 7px 26px #10151055;box-sizing:border-box;
      transition:transform .48s cubic-bezier(.2,.76,.24,1)}
    .face{position:relative;width:31px;height:28px;flex:none;background:#b9ed9e;border-radius:44% 55% 48% 47%;box-shadow:inset 0 -4px 0 #85c777}
    .face:before{content:'';position:absolute;top:11px;left:8px;width:4px;height:5px;background:#25382a;border-radius:50%;box-shadow:10px 0 #25382a}
    .face:after{content:'';position:absolute;top:17px;left:13px;width:5px;height:3px;border-bottom:1px solid #25382a;border-radius:50%}
    .ring{position:absolute;border:2px solid #aee69b;border-radius:8px;box-shadow:0 0 0 1px #203327,0 0 15px #82be786e;box-sizing:border-box}
    .still{transition:none}
  `);
  shadow.adoptedStyleSheets = [style];
  const guide = document.createElement('div');
  guide.className = reducedMotion ? 'guide still' : 'guide';
  guide.setAttribute('role','status');
  const face = document.createElement('span');
  face.className = 'face';
  const text = document.createElement('span');
  text.textContent = target ? (explanation || label) : wanted
    ? `I couldn’t find “${label}” on this page.` : explanation;
  guide.append(face, text);
  guide.style.transform = `translate(${Math.max(8, innerWidth/2-100)}px,${Math.max(8,innerHeight-140)}px)`;
  const ring = document.createElement('div');
  ring.className = 'ring';
  if (target) shadow.append(ring);
  shadow.append(guide);
  document.documentElement.append(host);
  const locate = () => {
    if (!target?.isConnected) { ring.hidden = true; return; }
    const {left, right, top, bottom} = target.getBoundingClientRect();
    const x = Math.max(3, left-4), y = Math.max(3, top-4);
    Object.assign(ring.style, {left:`${x}px`,top:`${y}px`,
      width:`${Math.max(0, Math.min(innerWidth-3,right+4)-x)}px`,
      height:`${Math.max(0, Math.min(innerHeight-3,bottom+4)-y)}px`});
    const w = guide.offsetWidth, h = guide.offsetHeight;
    const gx = Math.max(8, Math.min(innerWidth-w-8,left));
    const gy = bottom+h+18 <= innerHeight-80 ? bottom+10 : Math.max(8,top-h-10);
    guide.style.transform = `translate(${gx}px,${gy}px)`;
  };
  requestAnimationFrame(() => requestAnimationFrame(() => {
    if (target) locate();
    else guide.style.transform = `translate(${Math.max(8,(innerWidth-guide.offsetWidth)/2)}px,36px)`;
  }));
  const lifetime = new AbortController();
  addEventListener('scroll',locate,{capture:true,passive:true,signal:lifetime.signal});
  addEventListener('resize',locate,{signal:lifetime.signal});
  setTimeout(() => { lifetime.abort(); host.remove(); }, 9000);
}
function clickWithGuide(label, reducedMotion) {
  const normalize = value => (value || '').replace(/\s+/g, ' ').trim().toLowerCase();
  const wanted = normalize(label);
  const matches = Array.from(document.querySelectorAll('a[href], button, [role="button"], [role="link"]')).filter(node => {
    const rect = node.getBoundingClientRect();
    return rect.width && rect.height && getComputedStyle(node).visibility === 'visible' &&
      [node.getAttribute('aria-label'), node.textContent].some(value => normalize(value) === wanted);
  });
  const target = matches.length === 1 ? matches[0] : null;
  const sensitive = /sign[ -]?(in|up)|log[ -]?(in|out)|register|account|checkout|purchase|buy|pay|submit|send|post|delete|remove|confirm|order/i;
  if (!target || target.matches(':disabled, [aria-disabled="true"], [type="submit"]') ||
      target.closest('form') || sensitive.test(wanted)) {
    showGuide(label, 'I could not safely identify a unique clickable element. Please continue yourself.', reducedMotion);
    return;
  }
  target.scrollIntoView({block:'center', inline:'nearest', behavior:'instant'});
  const host = document.createElement('div');
  host.id = 'airspace-ai-pointer';
  host.style.cssText = 'position:fixed;left:0;top:0;z-index:2147483647;pointer-events:none;font:24px sans-serif;color:#b9ed9e;text-shadow:0 1px 3px #000;transition:transform .55s ease';
  host.textContent = '➤';
  document.documentElement.append(host);
  const rect = target.getBoundingClientRect();
  host.style.transform = `translate(${innerWidth/2}px,${innerHeight/2}px)`;
  let stopped = false;
  const stop = () => { stopped = true; host.remove(); };
  addEventListener('airspace-stop', stop, {once:true});
  const onKey = e => { if (e.key === 'Escape') stop(); };
  addEventListener('keydown', onKey);
  requestAnimationFrame(() => requestAnimationFrame(() => {
    host.style.transform = `translate(${rect.left + rect.width/2}px,${rect.top + rect.height/2}px)`;
  }));
  setTimeout(() => {
    if (!stopped && target.isConnected) target.click();
    host.remove();
    removeEventListener('airspace-stop', stop);
    removeEventListener('keydown', onKey);
  }, reducedMotion ? 50 : 650);
}
