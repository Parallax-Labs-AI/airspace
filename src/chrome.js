'use strict';
const pane = document.body.dataset.pane;
const ui = document.querySelector('#ui');
const icons = {
  about:'f05a', menu:'f142', back:'f060', forward:'f061', reload:'f2f9', new:'2b', close:'f00d', pin:'f08d',
  web:'f0ac', search:'f002', home:'f1d8', workspace:'f5fd', chevron:'f078',
  downloads:'f019', settings:'f1de', ai:'e2ca', devtools:'f121', address:'f0ac',
  enter:'f064', pause:'f04c', resume:'f04b', cancel:'f00d', file:'f15b', check:'f00c',
  attach:'f0c6', image:'f03e', actions:'f0a6', copy:'f0c5', collapse:'f2d1', expand:'f2d0', reset:'f2ea', secure:'f023', clear:'f2ed'
};
function el(tag, cls='', text='') {
  const node=document.createElement(tag);
  node.className=cls;
  node.textContent=text;
  return node;
}
function icon(name) {
  const node=el('i','',String.fromCodePoint(parseInt(icons[name],16)));
  node.ariaHidden='true';
  return node;
}
function send(action,value='') {
  const bytes=new TextEncoder().encode(JSON.stringify([action,String(value)]));
  const token=btoa(String.fromCharCode(...bytes)).replaceAll('+','-').replaceAll('/','_').replace(/=+$/,'');
  location.assign('https://airspace.invalid/command/'+token);
}
function button(name,label,action=name,value='',text='') {
  const b=el('button',text?'label':'');
  b.title=b.ariaLabel=label;
  if(name)b.append(icon(name));
  if(text)b.append(el('span','',text));
  b.onclick=typeof action==='function'?action:()=>send(action,value);
  return b;
}
let state, lastTabs;
const tabRows = new Map(), pinnedRows = new Map();
const strip=el('div','strip'), tabs=el('div','tabs'), bar=el('div','bar');
const sidebarScroll=el('div','sidebar-scroll'), pinnedGrid=el('div','pinned-grid');
pinnedGrid.setAttribute('aria-label','Pinned tabs');
const pinnedDivider=el('div','pinned-divider');
pinnedDivider.setAttribute('aria-hidden','true');
const sideFooter=el('div','side-footer');
const workspaceButton=button('workspace','Spaces');
workspaceButton.classList.add('space-current');
const spaceChevron=icon('chevron');spaceChevron.className='space-chevron';
workspaceButton.append(el('span','space-current-name','Personal'),spaceChevron);
const spaceSwitcher=el('div','space-switcher');
spaceSwitcher.append(workspaceButton);
sidebarScroll.append(pinnedGrid,pinnedDivider,spaceSwitcher,tabs);
const workspacePanel=el('section','workspace-panel');
workspacePanel.hidden=true;workspacePanel.setAttribute('aria-label','Spaces');
spaceSwitcher.append(workspacePanel);
workspaceButton.setAttribute('aria-expanded','false');
workspaceButton.onclick=()=>{if(workspacePanel.hidden)openSpaces();else hideWorkspaces();};
sideFooter.append(button('new','New tab','newThenPick'),button('settings','Settings','settings'));
strip.append(sidebarScroll,sideFooter);
function useFavicon(row, source, backup='') {
  if(!source)return;
  const fallback=row.firstChild;
  const image=el('img','favicon');
  image.alt='';
  image.onerror=()=>{if(backup){const next=backup;backup='';image.src=next;}else image.replaceWith(fallback);};
  fallback.replaceWith(image);
  image.src=source;
}
function resultFavicon(url, tab) {
  if(tab?.favicon)return tab.favicon;
  return URL.canParse(url)?siteIcons[new URL(url).origin]:null;
}
function tabIconKind(t) {
  return t.title==='New tab'?'home':'web';
}
function syncTabIcon(pick, row, t) {
  const kind=tabIconKind(t), fav=t.favicon||'', backup=t.fallbackFavicon||'';
  if(row.dataset.kind===kind&&row.dataset.fav===fav&&row.dataset.backup===backup)return;
  row.dataset.kind=kind;
  row.dataset.fav=fav;
  row.dataset.backup=backup;
  const fresh=icon(kind), old=pick.querySelector('i,img.favicon');
  if(old)old.replaceWith(fresh); else pick.prepend(fresh);
  useFavicon(pick,fav,backup);
}
function renderTabs(s) {
  const currentWorkspace=s.workspaceData?.workspaces.find(w=>w.id===s.workspaceData.active);
  workspaceButton.querySelector('.space-current-name').textContent=currentWorkspace?.name||'Personal';
  workspaceButton.title=workspaceButton.ariaLabel='Switch space · '+(currentWorkspace?.name||'Personal');
  const pinUrls=currentWorkspace?.pinned||[];
  const key=JSON.stringify([s.active,s.tabs,pinUrls,s.pinnedIcons,s.workspaceData?.active]);
  if(key===lastTabs)return;
  lastTabs=key;
  const animate=!s.reduceMotion&&!matchMedia('(prefers-reduced-motion: reduce)').matches;
  const prevTop=new Map();
  for(const [id,row] of tabRows) {
    if(row.dataset.closing!=='1')prevTop.set(id,row.getBoundingClientRect().top);
  }
  const desired=new Set(s.tabs.map(t=>t.id));
  for(const [id,row] of tabRows) {
    if(desired.has(id)||row.dataset.closing==='1')continue;
    row.dataset.closing='1';
    tabRows.delete(id);
    if(!animate){row.remove();continue;}
    row.remove();
  }
  for(const t of s.tabs) {
    let row=tabRows.get(t.id);
    if(!row){
      row=el('div','tab');
      row.dataset.id=t.id;
      const pick=button(tabIconKind(t),t.title,'select',t.id,t.title);
      const close=button('close','Close tab','close',t.id);
      close.classList.add('tab-close');
      row.append(pick,close);
      row.onauxclick=e=>{if(e.button===1)send('close',t.id)};
      row.oncontextmenu=e=>{e.preventDefault();send('pin',t.id)};
      tabRows.set(t.id,row);
      if(animate){
        row.classList.add('tab-enter');
        row.addEventListener('animationend',()=>row.classList.remove('tab-enter'),{once:true});
      }
    }
    row.classList.toggle('active',s.active===t.id);
    row.classList.remove('pinned');
    row.classList.toggle('pinned-tab',!!t.pinned);
    const pick=row.firstElementChild;
    pick.title=pick.ariaLabel=t.title;
    const label=pick.querySelector('span');
    if(label.textContent!==t.title)label.textContent=t.title;
    syncTabIcon(pick,row,t);
    tabs.append(row);
  }
  const desiredPins=new Set(pinUrls);
  for(const [address,tile] of pinnedRows)if(!desiredPins.has(address)){tile.remove();pinnedRows.delete(address);}
  const knownNames={'youtube.com':'YouTube','x.com':'X','tiktok.com':'TikTok','instagram.com':'Instagram','open.spotify.com':'Spotify','twitch.tv':'Twitch'};
  const instagramBackup='data:image/svg+xml,'+encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#d34c9b" stroke-width="2.4"><rect x="3" y="3" width="18" height="18" rx="5"/><circle cx="12" cy="12" r="4.2"/><circle cx="17.4" cy="6.7" r="1.2" fill="#d34c9b" stroke="none"/></svg>');
  for(const address of pinUrls){
    let parsed;try{parsed=new URL(address)}catch{continue;}
    const host=parsed.hostname.replace(/^www\./,'');
    const open=s.tabs.find(tab=>tab.pinUrl===address||tab.url===address);
    let sameOrigin=false;try{sameOrigin=!!open&&new URL(open.url).origin===parsed.origin}catch{}
    const label=(sameOrigin&&open.title&&open.title!=='New tab'?open.title:null)||knownNames[host]||host;
    const remoteIcon=knownNames[host]?(host==='instagram.com'?'https://static.cdninstagram.com/rsrc.php/yr/r/rzWiSjZRxk5.webp':'https://www.google.com/s2/favicons?domain='+encodeURIComponent(parsed.hostname)+'&sz=64'):'';
    const favicon=(sameOrigin&&open.favicon)||s.pinnedIcons?.[parsed.origin]||remoteIcon;
    const appearance={title:label,favicon,pinned:true,fallbackFavicon:host==='instagram.com'?instagramBackup:''};
    let tile=pinnedRows.get(address);
    if(!tile){
      tile=el('div','tab pinned');
      const choose=button('web',label,'openPinned',address,label);
      tile.append(choose);
      tile.onauxclick=e=>{if(e.button===1){const tab=state.tabs.find(t=>t.pinUrl===address||t.url===address);if(tab)send('close',tab.id)}};
      tile.oncontextmenu=e=>{e.preventDefault();send('unpinPinned',address)};
      pinnedRows.set(address,tile);
    }
    tile.classList.toggle('active',!!open&&s.active===open.id);
    const choose=tile.firstElementChild;
    choose.title=choose.ariaLabel=label;
    choose.querySelector('span').textContent=label;
    syncTabIcon(choose,tile,appearance);
    pinnedGrid.append(tile);
  }
  const hasPinned=desiredPins.size>0;
  pinnedGrid.hidden=!hasPinned;
  pinnedDivider.hidden=!hasPinned;
  tabRows.get(s.active)?.scrollIntoView({block:'nearest',inline:'nearest'});
  if(animate){
    for(const t of s.tabs){
      const row=tabRows.get(t.id);
      if(!row||!prevTop.has(t.id))continue;
      const dy=prevTop.get(t.id)-row.getBoundingClientRect().top;
      if(Math.abs(dy)>1)row.animate(
        [{transform:`translateY(${dy}px)`},{transform:'translateY(0)'}],
        {duration:280,easing:'cubic-bezier(.22,1,.36,1)'}
      );
    }
  }
}
let workspaceEditing=false;
function hideWorkspaces(){workspacePanel.hidden=true;workspaceButton.setAttribute('aria-expanded','false');workspaceEditing=false;}
function openSpaces(){
  workspacePanel.hidden=false;workspaceButton.setAttribute('aria-expanded','true');renderWorkspaces();
}
function renderWorkspaces(){
  if(!state?.workspaceData)return;
  workspaceEditing=false;workspacePanel.replaceChildren();
  const data=state.workspaceData,current=data.workspaces.find(w=>w.id===data.active);
  if(!current)return;
  const heading=el('div','workspace-heading');heading.append(el('strong','','Spaces'));
  heading.append(button('close','Close spaces',hideWorkspaces));workspacePanel.append(heading);
  const list=el('div','workspace-list');
  for(const w of data.workspaces){
    const row=el('div','space-row');
    const item=button('',w.name,()=>{if(w.id!==data.active){hideWorkspaces();send('workspaceSwitch',w.id)}},'',w.name);
    if(w.id===data.active)item.setAttribute('aria-current','true');
    row.append(item);
    if(data.workspaces.length>1){
      const remove=button('clear','Delete '+w.name,()=>{
        if(row.querySelector('.space-confirm'))return;
        const confirm=el('div','space-confirm');confirm.setAttribute('role','group');confirm.setAttribute('aria-label','Confirm deleting '+w.name);
        confirm.append(el('span','','Delete this space and close its tabs?'));
        const cancel=button('','Cancel',()=>confirm.remove(),'','Cancel');
        const accept=button('','Confirm deletion',()=>{hideWorkspaces();send('workspaceDelete',w.id)},'','Delete');
        accept.classList.add('danger');confirm.append(cancel,accept);row.append(confirm);cancel.focus();
      });remove.classList.add('space-delete');row.append(remove);
    }
    list.append(row);
  }
  workspacePanel.append(list);
  const add=button('new','Create space',()=>{hideWorkspaces();send('workspaceCreate')},'','New space');
  add.classList.add('workspace-add');workspacePanel.append(add);
  const edit=button('settings','Customize this space',()=>showWorkspaceEditor(current),'','Customize');
  edit.classList.add('workspace-edit');workspacePanel.append(edit);
}
window.airspaceOpenWorkspaces=()=>{
  if(pane!=='side')return;
  openSpaces();
  workspacePanel.querySelector('button')?.focus();
};
function showWorkspaceEditor(current){
  workspaceEditing=true;workspacePanel.replaceChildren();
  const header=el('div','workspace-heading');header.append(button('back','Back to spaces',renderWorkspaces),el('strong','','Customize space'));workspacePanel.append(header);
  const form=el('form','workspace-form');
  function field(label,value,multiline=false){
    const wrapper=el('label','workspace-field');wrapper.append(el('span','',label));
    const input=el(multiline?'textarea':'input');input.value=value;input.placeholder=multiline?'One address per line':'https://example.com';
    if(multiline){input.rows=3;input.spellcheck=false}else input.maxLength=2048;
    wrapper.append(input);form.append(wrapper);return input;
  }
  const name=field('Name',current.name);name.maxLength=48;name.placeholder='Space name';
  const themeLabel=el('span','workspace-label','Theme');form.append(themeLabel);
  const choices=el('div','workspace-choices');let theme=current.theme;
  for(const [value,text] of [[0,'Dark'],[1,'Light']]){
    const choice=button('',text,()=>{theme=value;for(const b of choices.children)b.setAttribute('aria-pressed',String(Number(b.dataset.value)===theme))},'',text);
    choice.type='button';choice.dataset.value=value;choice.setAttribute('aria-pressed',String(value===theme));choices.append(choice);
  }
  form.append(choices);
  const accentLabel=el('span','workspace-label','Accent');form.append(accentLabel);
  const accents=el('div','workspace-accents');let accent=current.accent;
  ['#83dac2','#ffba76','#ffa4b5','#b0dc86','#d6dbdf'].forEach((color,value)=>{
    const choice=button('','Accent '+(value+1),()=>{accent=value;for(const b of accents.children)b.setAttribute('aria-pressed',String(Number(b.dataset.value)===accent))});
    choice.type='button';choice.dataset.value=value;choice.style.setProperty('--swatch',color);choice.setAttribute('aria-pressed',String(value===accent));accents.append(choice);
  });
  const customColor=el('input','space-color');customColor.type='color';customColor.value='#'+(current.customAccent??0xb0dc86).toString(16).padStart(6,'0');customColor.setAttribute('aria-label','Custom space accent');
  customColor.oninput=()=>{accent=5;for(const b of accents.querySelectorAll('button'))b.setAttribute('aria-pressed','false')};accents.append(customColor);
  form.append(accents);
  const wallpaperLabel=el('span','workspace-label','Wallpaper');form.append(wallpaperLabel);
  const wallpaperNames=['Daily fields','Rolling hills','Sunset','Alpine meadow','Golden wheat','Plain','My photo','Quiet Mountains','Mountain Tree','Mountain Peaks','Lake Reflection','Misty Mountains','Sunlit Forest','Sunset Hills','Desert Dunes','Mountain Path','Golden Countryside','Alpine Forest','Coastal Sunset','Irish Lake','Mountain Reflection'];
  let wallpaper=current.wallpaper;
  const wallpaperButton=button('', 'Change wallpaper',()=>{
    wallpaper=(wallpaper+1)%wallpaperNames.length;if(wallpaper===6&&!state.hasPhoto)wallpaper=7;wallpaperButton.querySelector('span').textContent=wallpaperNames[wallpaper];
  },'',wallpaperNames[wallpaper]);
  wallpaperButton.type='button';wallpaperButton.classList.add('workspace-wallpaper');form.append(wallpaperButton);
  const home=field('Homepage',current.home);
  const pins=field('Pinned sites',current.pinned.join('\n'),true);
  const pinToggle=el('label','workspace-pin-toggle');
  const pinCheck=el('input');pinCheck.type='checkbox';pinCheck.checked=!!current.openPinnedOnStartup;
  pinToggle.append(pinCheck,el('span','','Open pinned sites on startup'));form.append(pinToggle);
  const startup=field('Open on startup',current.startup.join('\n'),true);
  const error=el('p','workspace-error');error.setAttribute('role','alert');form.append(error);
  const actions=el('div','workspace-actions');const save=button('check','Save space',()=>{},'','Save');save.type='submit';actions.append(save);
  if(state.workspaceData.workspaces.length>1){
    const remove=button('close','Delete space',()=>{if(remove.dataset.confirm==='1'){hideWorkspaces();send('workspaceDelete',current.id)}else{remove.dataset.confirm='1';remove.title='Confirm deletion';remove.querySelector('span').textContent='Confirm delete'}},'','Delete');
    remove.type='button';actions.append(remove);
  }
  form.append(actions);workspacePanel.append(form);
  form.onsubmit=e=>{
    e.preventDefault();
    const valid=url=>{try{if(url==='airspace://home/'||url==='airspace://home')return 'airspace://home/';const u=new URL(url);return ['http:','https:'].includes(u.protocol)&&!u.username&&!u.password?u.href:null}catch{return null}};
    const parse=value=>value.split(/\r?\n/).map(v=>v.trim()).filter(Boolean);
    const homeValue=valid(home.value.trim()||'airspace://home/'),pinValues=parse(pins.value),startupValues=parse(startup.value);
    if(!name.value.trim()||!homeValue||[...pinValues,...startupValues].some(url=>!valid(url)||valid(url)==='airspace://home/')||pinValues.length>24||startupValues.length>24){error.textContent='Enter a name and valid http or https addresses (up to 24 per list).';return;}
    const updated={...current,name:name.value.trim(),theme,accent,customAccent:parseInt(customColor.value.slice(1),16),wallpaper,openPinnedOnStartup:pinCheck.checked,home:homeValue,pinned:[...new Set(pinValues.map(valid))],startup:[...new Set(startupValues.map(valid))]};
    hideWorkspaces();send('workspaceSave',JSON.stringify(updated));
  };
}
const suggestedSites=[
  {title:'Wikipedia',url:'https://www.wikipedia.org/'},
  {title:'YouTube',url:'https://www.youtube.com/'},
  {title:'GitHub',url:'https://github.com/'},
];
const back=button('back','Back (Alt+Left)'), forward=button('forward','Forward (Alt+Right)');
const downloads=button('downloads','Downloads (Ctrl+J)');
downloads.hidden=true;
const homeButton=button('home','Home');
homeButton.hidden=true;
bar.append(back,forward,button('reload','Reload (Ctrl+R)'),homeButton,downloads,
  button('menu','Airspace menu'));
const caption=el('div','caption');
const maximize=button('','Maximize','maximize');
window.setMaximized=maximized=>{
  maximize.classList.toggle('restore',maximized);
  maximize.title=maximize.ariaLabel=maximized?'Restore down':'Maximize';
};
if(pane==='top'){
  caption.append(button('','Minimize','minimize'),maximize,button('','Close window','closeWindow'));
  bar.insertBefore(el('div','drag-grip'),downloads);
  ui.append(bar,caption);
}
if(pane==='side')ui.append(strip);
const wallpaperColors=__WALLPAPER_COLORS__;
const glassCanvas=el('canvas');
glassCanvas.width=6;
glassCanvas.height=4;
let previousGlass='';
if(pane==='top'||pane==='side'){
  const glass=el('div','chrome-glass');
  glass.setAttribute('aria-hidden','true');
  glass.append(glassCanvas);
  document.body.prepend(glass);
}
function paintGlass(s){
  if(pane!=='top'&&pane!=='side')return;
  const now=new Date();
  const day=Math.floor(Date.UTC(now.getFullYear(),now.getMonth(),now.getDate())/86400000);
  const daily=(day%2)+2*(Math.imul(Math.floor(day/2),0x9e3779b1)>>>31);
  const colors=s.surfaceStyle===1||s.wallpaper===5||s.wallpaper===6?null:wallpaperColors[s.wallpaper>=7?s.wallpaper-3:s.wallpaper>0&&s.wallpaper<5?s.wallpaper-1:daily];
  const key=JSON.stringify(colors);
  if(key===previousGlass)return;
  previousGlass=key;
  glassCanvas.parentElement.hidden=!colors;
  if(!colors)return;
  const context=glassCanvas.getContext('2d');
  colors.forEach((value,index)=>{
    context.fillStyle='#'+value.toString(16).padStart(6,'0');
    context.fillRect(index%6,Math.floor(index/6),1,1);
  });
}
// Use the sidebar's own background colors for the renderer's left corners.
let previousSideCorners='';
function paintSidebar(s){
  if(pane!=='side')return;
  const now=new Date();
  const day=Math.floor(Date.UTC(now.getFullYear(),now.getMonth(),now.getDate())/86400000);
  const daily=(day%2)+2*(Math.imul(Math.floor(day/2),0x9e3779b1)>>>31);
  const colors=s.surfaceStyle===1||s.wallpaper===5||s.wallpaper===6?null:wallpaperColors[s.wallpaper>=7?s.wallpaper-3:s.wallpaper>0&&s.wallpaper<5?s.wallpaper-1:daily];
  const base=parseInt(s.frame.slice(1),16);
  const shade=(color)=>{
    if(!colors)return s.frame.slice(1);
    const alpha=s.surfaceStyle===2?(s.theme===0?.42:.24):(s.theme===0?.22:.14);
    const brightness=s.theme===0?.62:1;
    return [16,8,0].map(shift=>{
      const b=(base>>shift)&255, c=(color>>shift)&255;
      return Math.round(b*(1-alpha)+c*brightness*alpha).toString(16).padStart(2,'0');
    }).join('');
  };
  const top=shade(colors?.[5]??base), bottom=s.sidebarFinish===1?top:shade(colors?.[23]??base);
  document.body.style.setProperty('--side-top','#'+top);
  document.body.style.setProperty('--side-bottom','#'+bottom);
  const key=top+','+bottom;
  if(key!==previousSideCorners){previousSideCorners=key;send('sideCorners',key)}
}
function toolbar(s) {
  window.setMaximized(s.maximized);
  back.hidden=forward.hidden=!s.navigation;
  back.disabled=!s.canBack;
  forward.disabled=!s.canForward;
  downloads.hidden=!s.showDownloads;
  homeButton.hidden=!s.homeButton;
  downloads.classList.toggle('on',s.downloading);

}
let historyIndex=[],siteIcons={};
window.airspaceHistory=(entries,icons)=>{
  siteIcons=icons;
  historyIndex=entries.flatMap((visit,recent)=>{
    if(!URL.canParse(visit.url))return [];
    const url=new URL(visit.url);
    const site=url.hostname.toLowerCase().replace(/^www\./,'');
    return [{visit,site,address:site+url.pathname.toLowerCase()+url.search.toLowerCase(),
      title:visit.title.toLowerCase(),score:Math.log2(visit.count+1)*5+12/(1+recent/12)}];
  });
  if(state && pane==='picker')suggestions();
};
function siteSuggestions(query) {
  const terms=query.toLowerCase().trim().replace(/^https?:\/\/(www\.)?|^www\./,'');
  const sites=new Set();
  return historyIndex.map(item=>{
    const {address,title}=item;
    const match=!terms?1:address.startsWith(terms)?4:title.startsWith(terms)?3:
      address.includes(terms)?2:title.includes(terms)?1:0;
    return {...item,match};
  }).filter(item=>item.match>0)
    .sort((a,b)=>b.match-a.match||(terms?b.score-a.score:0))
    .filter(item=>{
      if(terms.includes('/'))return true;
      if(sites.has(item.site))return false;
      sites.add(item.site);
      return true;
    }).slice(0,6).map(item=>item.visit);
}
function displayAddress(url) {
  return url.replace(/^https?:\/\/(www\.)?/i,'').replace(/\/$/,'');
}
function shortAddress(value) {
  if(!URL.canParse(value))return value;
  const url=new URL(value);
  if(!/^https?:$/.test(url.protocol))return value;
  const label=displayAddress(url.origin+url.pathname);
  const maximum=42;
  if(label.length>maximum)return label.slice(0,maximum-1)+'…';
  return url.search||url.hash?label+'…':label;
}
function historyChoice(visit) {
  for(const [engine,endpoint] of Object.entries(engines)){
    if(visit.url.startsWith(endpoint)){
      const query=new URL(visit.url).searchParams.get('q');
      if(query)return {...visit,title:query,detail:'Recent '+engine+' search',icon:'search'};
    }
  }
  return {...visit,title:visit.title||shortAddress(visit.url),detail:shortAddress(visit.url),icon:'web'};
}
function menu(s){
  const pinned=s.tabs.find(t=>t.id===s.active)?.pinned;
  ui.replaceChildren();
  const groups = [
    [
      ['new','New tab','Ctrl+T'],['home','Home'],['pin',pinned?'Unpin tab':'Pin tab']
    ],
    [
      ['reload','Reload','Ctrl+R'],['downloads','Downloads','Ctrl+J'],
      ...(s.aiAvailable?[['ai','Airspace AI','Ctrl+Shift+J']]:[]),
      ...(s.aiAvailable&&/^https?:/.test(s.address)?[['ai','Summarize this page','','aiPage','Summarize this page']]:[]),
      ['devtools','Developer tools','F12']
    ],
    [['settings','Settings','Ctrl+,'],['about','About Airspace']]
  ];
  groups.forEach((group,index)=>{
    if(index)ui.append(el('hr','menu-divider'));
    for(const [name,label,key,action,value] of group){
      const item=button(name,label,action||name,value||'',label);
      if(key)item.append(el('small','',key));
      ui.append(item);
    }
  });
}
function contextMenu(items){
  ui.replaceChildren();ui.setAttribute('role','menu');
  for(const entry of items||[]){
    if(entry.separator){ui.append(el('hr','context-divider'));continue;}
    if(entry.heading){const heading=el('div','context-heading',entry.label);heading.style.paddingLeft=(12+entry.depth*12)+'px';ui.append(heading);continue;}
    const row=button('',entry.label,'contextChoose',entry.id,entry.label);row.classList.add('context-item');row.disabled=!entry.enabled;row.setAttribute('role','menuitem');row.style.paddingLeft=(12+entry.depth*12)+'px';
    if(entry.checked)row.prepend(el('span','context-check','✓'));
    if(entry.shortcut)row.append(el('small','context-shortcut',entry.shortcut));
    ui.append(row);
  }
}
if(pane==='context')document.addEventListener('contextmenu',event=>event.preventDefault());
if(pane==='context')document.addEventListener('keydown',event=>{
  if(event.key==='Escape'){event.preventDefault();send('contextDismiss');return;}
  if(!['ArrowDown','ArrowUp','Home','End'].includes(event.key))return;
  const rows=[...ui.querySelectorAll('button:not(:disabled)')];if(!rows.length)return;event.preventDefault();
  let i=rows.indexOf(document.activeElement);i=event.key==='Home'?0:event.key==='End'?rows.length-1:(i+(event.key==='ArrowDown'?1:-1)+rows.length)%rows.length;rows[i].focus();
});
const engines={DuckDuckGo:'https://duckduckgo.com/?q=',Google:'https://www.google.com/search?q=',
  Bing:'https://www.bing.com/search?q=',Brave:'https://search.brave.com/search?q='};
function destination(input,engine) {
  const raw=input.trim();
  if(!raw)return null;
  if(/^airspace:\/\/(?:downloads|ai|new-tab)?\/?$/i.test(raw))
    return {title:raw,icon:'home',action:'protocol',url:raw.toLowerCase()};
  if(/^airspace:\/\/page-source\/[a-z0-9.%_~-]+$/i.test(raw))
    return {title:'Page source',icon:'home',url:raw};
  if(/^airspace:/i.test(raw)){
    const url=raw.toLowerCase().replace(/\/$/,'');
    if(/^airspace:\/\/settings\/(about|appearance|tabs|search|downloads|privacy|accessibility|ai|reset)$/.test(url))
      return {title:url,icon:'home',url};
    if(['airspace://settings','airspace://home','airspace://welcome'].includes(url))
      return {title:url,icon:'home',url:url+'/'};
    return {title:'Unknown Airspace page',icon:'web'};
  }
  if(raw.length>4096)return {title:'Address is too long',icon:'web'};
  const local=/^(localhost|127\.\d+\.\d+\.\d+|\[::1\])([:/?#]|$)/i.test(raw);
  if(/^https?:\/\//i.test(raw)||local||/^[^\s/:@]+\.[^\s/:@]+(:\d+)?([/?#]|$)/.test(raw)){
    try {
      const url=new URL(/^https?:\/\//i.test(raw)?raw:(local?'http://':'https://')+raw);
      if(!url.username&&!url.password&&url.href.length<=16384)return {title:url.href,icon:'web',url:url.href};
    } catch {}
    return {title:'Check the address and try again',icon:'web'};
  }
  if(/^[a-z][\w+.-]*:\/\//i.test(raw))return {title:'Use an HTTP or HTTPS address',icon:'web'};
  if(encodeURIComponent(raw).length>16000)return {title:'Search is too long',icon:'search'};
  return {title:'Search '+engine+' for “'+raw+'”',icon:'search',url:engines[engine]+encodeURIComponent(raw)};
}
const field=el('input'), results=el('div','results'), mode=el('small');
let selected=0;
function highlight() {
  [...results.children].forEach((b,i)=>b.classList.toggle('chosen',i===selected));
  results.children[selected]?.scrollIntoView({block:'nearest'});
}
function suggestions() {
  results.replaceChildren();
  const q=field.value.trim(), aiPrompt=q.match(/^@ai(?:\s+(.*))?$/i);
  if(aiPrompt){
    const label=state.aiAvailable?'Ask Airspace AI':'Airspace AI status';
    results.append(button('ai',label,'ai',aiPrompt[1]||'',label));
    selected=0;
    highlight();
    return;
  }
  const dest=destination(q,state.search);
  const matches=q?state.tabs.filter(t=>t.title.toLowerCase().includes(q.toLowerCase())||t.url.toLowerCase().includes(q.toLowerCase())):[];
  const history=siteSuggestions(q);
  const added=new Set();
  function addDestination(){
    if(!dest){
      results.append(button(state.pickerEditing?'close':'new',state.pickerEditing?'Keep current page':'New blank tab','blank','',state.pickerEditing?'Keep current page':'New blank tab'));
      return;
    }
    const go=button(dest.icon,dest.title,dest.action||'navigate',dest.url,dest.title);
    go.disabled=!dest.url;
    if(dest.icon==='web'&&dest.url)useFavicon(go,resultFavicon(dest.url,state.tabs.find(tab=>tab.url===dest.url)));
    results.append(go);
    if(dest.url)added.add(dest.url);
  }
  const hasPrefix=history.some(site=>site.url.replace(/^https?:\/\/(www\.)?/,'').toLowerCase().startsWith(q.toLowerCase()));
  const prioritizeHistory=dest?.icon==='search'&&hasPrefix;
  if(!prioritizeHistory)addDestination();
  for(const site of history){
    if(added.has(site.url))continue;
    const tab=state.tabs.find(t=>t.url===site.url);
    const entry=historyChoice(site);
    const switchTab=tab&&!state.pickerTarget;
    const row=button(entry.icon,site.url,switchTab?'select':'navigate',switchTab?tab.id:site.url,entry.title);
    if(entry.icon==='web')useFavicon(row,resultFavicon(site.url,tab));
    row.append(el('small','',switchTab?'Switch to tab':entry.detail));
    results.append(row);
    added.add(site.url);
  }
  if(prioritizeHistory)addDestination();
  for(const site of (q&&state.suggestedSites?suggestedSites:[])){
    const host=displayAddress(site.url);
    if(q&&!host.toLowerCase().startsWith(q.toLowerCase())||added.has(site.url))continue;
    const row=button('web',site.url,'navigate',site.url,site.title);
    useFavicon(row,resultFavicon(site.url));
    row.append(el('small','','Suggested · '+host));
    results.append(row);
    added.add(site.url);
  }
  if(state.aiAvailable){
    const ask=button('ai','Ask Airspace AI','ai',q,'Ask Airspace AI');
    ask.append(el('small','','@ai'));
    results.append(ask);
  }
  for(const t of matches){
    if(added.has(t.url)||t.id===state.pickerTarget||state.pickerTarget&&!t.url)continue;
    const useNew=!!state.pickerTarget;
    const b=button(t.pinned?'pin':t.url?'web':'home',t.url||t.title,useNew?'navigate':'select',useNew?t.url:t.id,t.title);
    useFavicon(b,resultFavicon(t.url,t));
    b.append(el('small','',useNew?displayAddress(t.url):t.id===state.active?'Current tab':'Switch to tab'));
    results.append(b);
  }
  selected=0;
  highlight();
}
if(pane==='picker'){
  const line=el('div','entry');
  field.maxLength=4096;
  field.autocomplete='off';
  field.spellcheck=false;
  field.placeholder='Search or enter an address';
  field.ariaLabel=field.placeholder;
  line.append(icon('search'),field,mode);
  ui.append(line,results,el('footer','','↑ ↓  Choose      Enter  Open      Esc  Dismiss'));
  field.oninput=suggestions;
  field.onkeydown=e=>{
    if(e.isComposing)return;
    if(e.key==='Escape'){e.preventDefault();e.stopPropagation();send('dismissPicker');return;}
    if(e.key==='Enter')results.children[selected]?.click();
    if(['ArrowUp','ArrowDown'].includes(e.key)){
      e.preventDefault();
      selected=(selected+(e.key==='ArrowUp'?-1:1)+results.children.length)%results.children.length;
      highlight();
    }
  };
}
if(pane==='inspector-controls'){
  const divider=el('div','inspector-divider');
  divider.tabIndex=0;
  divider.setAttribute('role','separator');
  divider.setAttribute('aria-orientation','vertical');
  divider.setAttribute('aria-label','Resize developer tools');
  let drag=null;
  divider.onpointerdown=e=>{
    if(e.button!==0)return;
    e.preventDefault();
    drag={x:e.screenX,width:state?.inspectorWidth||460};
    divider.setPointerCapture(e.pointerId);
  };
  divider.onpointermove=e=>{
    if(drag)send('inspectorWidth',Math.round(drag.width+drag.x-e.screenX));
  };
  const finish=()=>{if(drag){drag=null;send('inspectorWidthSave');}};
  divider.onpointerup=finish;
  divider.onpointercancel=finish;
  divider.onlostpointercapture=finish;
  divider.onkeydown=e=>{
    if(e.key!=='ArrowLeft'&&e.key!=='ArrowRight')return;
    e.preventDefault();
    send('inspectorWidth',(state?.inspectorWidth||460)+(e.key==='ArrowLeft'?10:-10));
    send('inspectorWidthSave');
  };
  ui.append(divider);
}
if(pane==='inspector-header'){
  const close=button('close','Close developer tools','inspectorClose');
  ui.append(close);
}

const statusLine=el('p');
function transfers(items) {
  const head=el('div','heading download-heading');
  head.append(el('h2','','Downloads'),button('settings','Download settings','downloadSettings'));
  ui.replaceChildren(head);
  if(!items.length)ui.append(el('p','','Files you download this session will appear here.'));
  for(const file of items){
    const row=el('div','transfer'), detail=el('div','detail');
    const size=n=>n<1024?n+' B':n<1048576?(n/1024).toFixed(1)+' KB':(n/1048576).toFixed(1)+' MB';
    detail.append(el('strong','',file.name||'Download'),el('p','',file.status+' · '+size(file.bytes)+(file.total>0?' of '+size(file.total):'')));
    row.append(icon(file.status==='Complete'?'check':'file'),detail);
    if(file.active){
      const progress=el('progress');
      progress.max=100;
      if(file.percent>=0)progress.value=file.percent;
      detail.append(progress);
      row.append(file.status==='Paused'?button('resume','Resume','resume',file.id):button('pause','Pause','pause',file.id),
        button('cancel','Cancel','cancel',file.id));
    }
    ui.append(row);
  }
  if(items.some(f=>!f.active))ui.append(button('clear','Clear finished','clearFinished','','Clear finished'));
}
const promptBox=el('textarea','ai-input');
const attachment=el('div','ai-attachment');
const imageContext=button('image','Attach an image','chooseAiImage');
const pageContext=button('attach','Include this tab','context');
const toolsButton=button('actions','Enable browser actions','aiTools');
const response=el('div','ai-response-text');
const permission=el('div','ai-review');
const replyStatus=el('p','ai-status');
replyStatus.setAttribute('role','status');
response.setAttribute('role','log');
let sendChat, lastHeight=-1;
function reportAiHeight(){
  const height=Math.ceil(ui.getBoundingClientRect().height);
  if(height===lastHeight)return;
  lastHeight=height;
  send(pane==='assistant'?'aiInputHeight':'aiReplyHeight',height);
}
if(pane==='assistant'){
  promptBox.placeholder='Ask Airspace AI…';
  promptBox.ariaLabel='Ask Airspace AI';
  promptBox.maxLength=4096;
  promptBox.rows=1;
  const submit=()=>{
    if(!state?.ai.ready||state.ai.busy||!promptBox.value.trim()||sendChat.disabled)return;
    sendChat.disabled=true;
    send('chat',promptBox.value);
  };
  promptBox.onkeydown=e=>{
    if(!e.isComposing&&e.key==='Enter'&&!e.shiftKey){
      e.preventDefault();
      submit();
    }
  };
  promptBox.oninput=()=>{
    promptBox.style.height='';
    if(promptBox.value)promptBox.style.height=Math.min(72,promptBox.scrollHeight)+'px';
  };
  sendChat=button('enter','Send message',submit);
  const line=el('div','ai-input-line');
  line.append(pageContext,imageContext,toolsButton,promptBox,sendChat);
  attachment.hidden=true;
  ui.append(line,attachment);
}
if(pane==='assistant-reply'){
  ui.classList.add('ai-reply-empty');
  ui.append(response,permission,replyStatus);
}
if(['assistant','assistant-reply'].includes(pane)) {
  new ResizeObserver(reportAiHeight).observe(ui);
  document.addEventListener('keydown',e=>{
    if(e.key==='Escape'||(e.ctrlKey&&e.shiftKey&&e.key.toLowerCase()==='j')){
      e.preventDefault();
      send('closeAi');
    }
  });
}
function renderPermission(action){
  permission.replaceChildren();
  permission.hidden=!action;
  if(!action)return;
  const message=el('div','ai-review-text');
  message.append(el('strong','',action.title));
  if(action.detail)message.append(el('p','ai-destination',action.detail));
  if(action.explanation)message.append(el('p','',action.explanation));
  const choices=el('div','ai-review-buttons');
  choices.append(button('close','Skip this action','denyAi',action.revision,'Skip'),
    button('check',action.approve,'approveAi',action.revision,action.approve));
  permission.append(message,choices);
}
window.airspaceFocus=key=>{
  if(key==='address'&&state){
    field.value=state.pickerEditing?state.address:'';
    field.focus();field.select();suggestions();
  }else if(key==='prompt')promptBox.focus();
};
window.airspaceUpdate=s=>{
  const old=state;
  state=s;
  if(pane==='side'&&!workspacePanel.hidden&&!workspaceEditing && JSON.stringify(old?.workspaceData)!==JSON.stringify(s.workspaceData))renderWorkspaces();
  document.body.style.setProperty('--base',s.base);
  document.body.style.setProperty('--frame',s.frame);
  paintGlass(s);
  document.body.style.setProperty('--accent',s.accent);
  window.__airspaceSetAccent?.(s.accent);
  const accentRgb=parseInt(s.accent.slice(1),16),accentLight=((accentRgb>>16)*299+((accentRgb>>8)&255)*587+(accentRgb&255)*114)/1000;
  document.body.style.setProperty('--accent-text',accentLight>150?'#17251d':'#ffffff');
  document.body.classList.toggle('compact',s.compact);
  document.body.dataset.theme=s.theme;
  document.body.dataset.uiText=s.uiText;
  document.body.classList.toggle('high-contrast',!!s.highContrast);
  document.body.classList.toggle('strong-focus',!!s.strongFocus);
  document.body.classList.toggle('hide-scrollbars',!!s.hideScrollbars);
  paintSidebar(s);
  document.body.classList.toggle('reduce-motion',s.reduceMotion);
  if(pane==='top')toolbar(s);
  if(pane==='side')renderTabs(s);
  if(pane==='picker'){
    mode.textContent=s.pickerEditing?'Current tab':'New tab';
    if(!old){if(s.pickerVisible)window.airspaceFocus('address');}
    else if(old.aiAvailable!==s.aiAvailable||JSON.stringify(old.tabs)!==JSON.stringify(s.tabs))suggestions();
  }
  if(pane==='menu'&&(!old||old.aiAvailable!==s.aiAvailable||old.active!==s.active))menu(s);
  if(pane==='context'&&JSON.stringify(old?.contextItems)!==JSON.stringify(s.contextItems))contextMenu(s.contextItems);
  if(pane==='downloads'&&JSON.stringify(old?.items)!==JSON.stringify(s.items))transfers(s.items);
  if(pane==='assistant'){
    const ai=s.ai;
    if(!old||old.ai.revision!==ai.revision){
      promptBox.value=ai.prompt;
      promptBox.oninput();
    }
    const hasPage=/^https?:/.test(s.address);
    const included=(ai.context||ai.tools)&&hasPage&&ai.contextAllowed;
    pageContext.title=!ai.contextAllowed?'Page text is disabled in Airspace AI settings':ai.tools&&hasPage?'Browser actions include this tab':included?'Remove tab context':'Include this tab';
    pageContext.ariaLabel=pageContext.title;
    pageContext.setAttribute('aria-pressed',String(included));
    toolsButton.title=ai.tools?'Turn off browser actions':'Enable browser actions. Shares a tab excerpt and acts on your request; press Esc to stop.';
    toolsButton.ariaLabel=toolsButton.title;
    toolsButton.setAttribute('aria-pressed',String(ai.tools));
    const disabled=!ai.ready||ai.busy||ai.loadingImage;
    pageContext.disabled=disabled||!hasPage||ai.tools||!ai.contextAllowed;
    imageContext.disabled=disabled;
    imageContext.title=ai.image?'Change image':'Attach an image';
    imageContext.ariaLabel=imageContext.title;
    toolsButton.disabled=disabled||!ai.toolsAllowed;
    sendChat.disabled=disabled;
    promptBox.disabled=!s.aiAvailable||ai.busy;
    if(!old||old.ai.image!==ai.image||old.ai.selection!==ai.selection||old.ai.busy!==ai.busy){
      attachment.replaceChildren();
      for(const [name, label, action] of [[ai.image,'Remove image','removeAiImage'],
                                            [ai.selection?'Selected text':'','Remove selection','removeSelection']]){
        if(!name)continue;
        const chip=el('span','ai-chip',name);
        const remove=button('close',label,action);
        remove.disabled=ai.busy;
        chip.append(remove);
        attachment.append(chip);
      }
      attachment.hidden=!attachment.childElementCount;
    }
  }
  if(pane==='assistant-reply'){
    const ai=s.ai;
    const answer=ai.answer||'';
    if(answer!==(old?.ai.answer||'')||!old){
      response.replaceChildren();
      if(answer)response.append(el('div','',answer),button('copy','Copy reply','copyAi',ai.answerIndex));
      response.hidden=!answer;
      response.scrollTop=0;
    }
    if(!old||JSON.stringify(old.ai.action)!==JSON.stringify(ai.action))renderPermission(ai.action);
    replyStatus.textContent=ai.status;
    replyStatus.hidden=!ai.status;
    replyStatus.classList.toggle('thinking',ai.busy||ai.loadingImage||(!ai.ready&&s.aiAvailable));
    ui.classList.toggle('ai-reply-empty',!answer&&!ai.action&&!ai.status);
    reportAiHeight();
  }
};
if(['top','side'].includes(pane))document.addEventListener('keydown',e=>{
  if(e.metaKey&&e.key.toLowerCase()==='t'){e.preventDefault();send('new')}
});
