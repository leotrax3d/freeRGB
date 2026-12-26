import {supabase,call} from './supabase.js';
import {lineChart,hover} from './chart.js';
import './style.css';
import catalog from './catalog.json';

const root=document.querySelector('#app');
const views={overview:'Übersicht',reports:'Berichte',effects:'Effekte'};
const labels={new:'Neu',in_progress:'In Bearbeitung',resolved:'Erledigt',spam:'Spam'};
const systems={windows:'Windows',linux:'Linux'};
const PAGE=50;
const state={step:'loading',email:'',enrol:null,factor:null,view:'overview',days:30,overview:null,reports:[],status:'',cause:null,before:null,report:null,note:'',effects:[],error:'',busy:false};

const esc=value=>String(value??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const date=value=>value?new Date(value).toLocaleString('de-DE',{dateStyle:'short',timeStyle:'short'}):'—';
const day=value=>new Date(value).toLocaleDateString('de-DE',{timeZone:'UTC'});
const count=value=>new Intl.NumberFormat('de-DE').format(value??0);
const system=value=>systems[value]??value;
const brand='<div class="brand"><i></i><i></i><i></i> freeRGB</div>';
const $=selector=>document.querySelector(selector);
// The service returns the SVG unescaped, and a # would end the address.
const picture=uri=>{const at=uri.indexOf(',')+1;return `data:image/svg+xml,${encodeURIComponent(uri.slice(at))}`;};
const off=()=>state.busy?'disabled':'';

function check({data,error}) {if(error)throw new Error(error.message);return data;}

async function task(work) {
  state.busy=true;state.error='';render();
  try{await work();}catch(e){state.error=e.message||'Verbindung fehlgeschlagen.';}
  finally{state.busy=false;render();}
}

//------------------------------------------------------------------- sign-in

// Password first, then a code from an authenticator app. The database refuses
// every admin function without both.
async function afterPassword() {
  const {data:{session}}=await supabase.auth.getSession();
  if(!session){state.step='password';return;}
  state.email=session.user.email;
  const level=check(await supabase.auth.mfa.getAuthenticatorAssuranceLevel());
  if(level.currentLevel==='aal2'){state.step='in';await load();return;}
  const factors=check(await supabase.auth.mfa.listFactors());
  const ready=factors.totp[0];
  if(ready){state.factor=ready.id;state.step='code';return;}
  for(const stale of factors.all.filter(f=>f.status!=='verified'))check(await supabase.auth.mfa.unenroll({factorId:stale.id}));
  const enrol=check(await supabase.auth.mfa.enroll({factorType:'totp',friendlyName:'freeRGB Admin'}));
  Object.assign(state,{enrol:enrol.totp,factor:enrol.id,step:'code'});
}

async function signOut() {
  await supabase.auth.signOut({scope:'local'});
  Object.assign(state,{step:'password',email:'',enrol:null,factor:null,overview:null,reports:[],report:null,effects:[],view:'overview'});
}

function renderLogin() {
  const notice=state.error?`<p role="alert" class="notice">${esc(state.error)}</p>`:'';
  const code=state.step==='code';
  const fields=code
    ?`${state.enrol?`<p>Scanne den Code einmalig mit einer Authenticator-App. Danach fragt die Anmeldung immer nach der Zahl aus dieser App.</p><img class="qr" alt="QR-Code für die Authenticator-App" src="${esc(picture(state.enrol.qr_code))}"><p class="subtle">Oder von Hand eingeben: <code>${esc(state.enrol.secret)}</code></p>`:''}<label>Code aus der Authenticator-App<input id="code" inputmode="numeric" autocomplete="one-time-code" pattern="[0-9 ]{6,7}" required autofocus ${off()}></label>`
    :`<label>E-Mail-Adresse<input id="email" type="email" autocomplete="username" required autofocus ${off()}></label><label>Passwort<input id="password" type="password" autocomplete="current-password" required ${off()}></label>`;
  root.innerHTML=`<div class="login">${brand}<h1>Admin-Anmeldung</h1>${notice}${state.step==='loading'?'<p>Bitte warten…</p>':`<form id="login">${fields}<button class="primary" ${off()}>${state.busy?'Bitte warten…':code?'Anmelden':'Weiter'}</button>${code?`<button type="button" id="cancel" ${off()}>Abbrechen</button>`:''}</form>`}</div>`;
  $('#cancel')?.addEventListener('click',()=>void task(signOut));
  $('#login')?.addEventListener('submit',e=>{
    e.preventDefault();
    if(code){
      const value=$('#code').value.replace(/\s/g,'');
      void task(async()=>{
        check(await supabase.auth.mfa.challengeAndVerify({factorId:state.factor,code:value}));
        state.enrol=null;await afterPassword();
      });
    }else{
      const [email,password]=[$('#email').value.trim(),$('#password').value];
      void task(async()=>{check(await supabase.auth.signInWithPassword({email,password}));await afterPassword();});
    }
  });
}

//---------------------------------------------------------------------- data

async function load() {
  if(state.view==='overview')state.overview=await call('admin_overview',{days:state.days});
  if(state.view==='reports')state.reports=await call('admin_reports',{status:state.status||null,cause:state.cause,before:state.before});
  if(state.view==='effects')state.effects=await call('admin_effects');
}

async function open(id) {
  state.report=await call('admin_report',{id});
  state.note=state.report?.note??'';
}

//--------------------------------------------------------------------- pages

const tile=(label,value,hint)=>`<div class="card"><span class="subtle">${label}</span><strong class="metric">${count(value)}</strong><span class="subtle">${hint}</span></div>`;

function shares(title,rows,name=value=>value) {
  const total=rows.reduce((sum,r)=>sum+r.count,0);
  return `<div class="card"><h2>${title}</h2><p class="subtle">Installationen, die diesen Monat aktiv waren</p>${rows.length?rows.slice(0,8).map(r=>`<div class="share"><span>${esc(name(r.name))}</span><span class="bar"><i style="width:${r.count/total*100}%"></i></span><span class="value">${Math.round(r.count/total*100)} % <small>(${count(r.count)})</small></span></div>`).join(''):'<p class="empty">Noch keine Daten</p>'}</div>`;
}

function renderOverview(content) {
  const o=state.overview;
  if(!o)return;
  const days=o.per_day.map(d=>({day:d.day,value:d.active}));
  content.innerHTML=`<div class="toolbar"><select id="days" aria-label="Zeitraum" ${off()}>${[7,30,90,365].map(n=>`<option value="${n}" ${state.days===n?'selected':''}>Letzte ${n} Tage</option>`).join('')}</select></div>
<div class="cards">${tile('Neue Installationen',o.installs,`${count(o.installs_total)} insgesamt`)}${tile('Heute aktiv',o.active_today,'Installationen')}${tile('Diesen Monat aktiv',o.active_month,'Installationen')}${tile('Offene Abstürze',o.open_crashes,'Berichte')}</div>
<div class="card block"><h2>Aktive Installationen pro Tag</h2><p class="subtle">Nur Nutzer, die zugestimmt haben. Tage in UTC.</p>${lineChart(days,'Aktive Installationen pro Tag')}<details><summary>Als Tabelle</summary><div class="scroll"><table><thead><tr><th>Tag</th><th class="num">Aktiv</th><th class="num">Installiert</th><th class="num">Gestartet</th><th class="num">davon Autostart</th><th class="num">Geöffnet</th><th class="num">Abgestürzt</th></tr></thead><tbody>${[...o.per_day].reverse().map(d=>`<tr><td>${day(d.day)}</td>${[d.active,d.installs,d.starts,d.autostarts,d.opens,d.crashes].map(v=>`<td class="num">${count(v)}</td>`).join('')}</tr>`).join('')}</tbody></table></div></details></div>
<div class="pair">${shares('Versionen',o.versions)}${shares('Systeme',o.systems,system)}</div>
<div class="card block"><h2>Abstürze nach Ursache</h2>${o.causes.length?`<div class="scroll"><table><thead><tr><th>Ursache</th><th>Version</th><th>System</th><th>Zuletzt</th><th class="num">Berichte</th></tr></thead><tbody>${o.causes.map((c,i)=>`<tr><td><button class="link" data-cause="${i}">${esc(c.cause||'Unbekannt')}</button></td><td>${c.versions.map(esc).join(', ')}</td><td>${c.systems.map(s=>esc(system(s))).join(', ')}</td><td>${date(c.last)}</td><td class="num">${count(c.reports)}</td></tr>`).join('')}</tbody></table></div>`:'<p class="empty">Keine offenen Abstürze</p>'}</div>`;
  hover(content.querySelector('.chart'),days);
  $('#days').onchange=e=>void task(async()=>{state.days=Number(e.target.value);await load();});
  content.querySelectorAll('[data-cause]').forEach(button=>button.onclick=()=>void task(async()=>{
    Object.assign(state,{view:'reports',cause:o.causes[button.dataset.cause].cause,status:'',before:null,report:null});await load();
  }));
}

function renderReports(content) {
  content.innerHTML=`<div class="toolbar"><select id="filter" aria-label="Status filtern" ${off()}><option value="">Alle Status</option>${Object.entries(labels).map(([key,label])=>`<option value="${key}" ${state.status===key?'selected':''}>${label}</option>`).join('')}</select><button id="first" ${off()}>Neueste</button><button id="older" ${state.reports.length<PAGE||state.busy?'disabled':''}>Ältere</button>${state.cause!==null?`<button id="all" ${off()}>Nur: ${esc(state.cause||'Unbekannt')} ✕</button>`:''}</div>
<div class="inbox"><div class="list">${state.reports.length?state.reports.map(r=>`<button class="item ${r.id===state.report?.id?'selected':''}" data-id="${esc(r.id)}"><div class="row"><span class="subtle">${r.crash?'Absturz':'Problem'} · ${esc(r.version)} · ${esc(system(r.os))}</span><span class="badge ${esc(r.status)}">${esc(labels[r.status]||r.status)}</span></div><strong>${esc(r.message||r.cause||'Ohne Beschreibung')}</strong><span class="subtle">${date(r.created_at)}</span></button>`).join(''):'<div class="card empty">Keine Berichte</div>'}</div><section class="detail" id="detail"><p class="empty">Einen Bericht auswählen</p></section></div>`;
  const reload=change=>()=>void task(async()=>{Object.assign(state,change());await load();});
  $('#filter').onchange=e=>reload(()=>({status:e.target.value,before:null}))();
  $('#first').onclick=reload(()=>({before:null}));
  $('#older').onclick=reload(()=>({before:state.reports.at(-1).created_at}));
  $('#all')?.addEventListener('click',reload(()=>({cause:null,before:null})));
  content.querySelectorAll('[data-id]').forEach(button=>button.onclick=()=>void task(()=>open(button.dataset.id)));
  const r=state.report;
  if(!r)return;
  $('#detail').innerHTML=`<div class="row"><h2>${r.crash?'Absturz':'Problem'}</h2><span class="subtle">${date(r.created_at)}</span></div><p class="subtle">freeRGB ${esc(r.version)} · ${esc(system(r.os))} · wird am ${day(new Date(r.created_at).getTime()+90*864e5)} gelöscht</p>${r.message?`<div class="message">${esc(r.message)}</div>`:''}${r.cause?`<p>${esc(r.cause)}</p>`:''}<pre class="payload">${esc(r.body)}</pre><form id="edit"><label>Status<select id="status" ${off()}>${Object.entries(labels).map(([key,label])=>`<option value="${key}" ${r.status===key?'selected':''}>${label}</option>`).join('')}</select></label><label>Eigene Notiz<textarea id="note" rows="4" maxlength="6000" ${off()}>${esc(state.note)}</textarea></label><div class="actions"><button class="primary" ${off()}>Speichern</button><button type="button" id="delete" class="danger" ${off()}>Bericht löschen</button></div></form>`;
  $('#note').oninput=e=>{state.note=e.target.value;};
  $('#edit').onsubmit=e=>{
    e.preventDefault();
    const change={id:r.id,status:$('#status').value,note:state.note};
    void task(async()=>{await call('admin_update_report',change);await open(r.id);await load();});
  };
  $('#delete').onclick=()=>confirmDelete(r.id);
}

function confirmDelete(id) {
  const dialog=document.createElement('dialog');
  dialog.innerHTML='<h2>Bericht löschen?</h2><p>Der Bericht und deine Notiz werden endgültig gelöscht.</p><div class="actions"><button id="keep">Abbrechen</button><button class="danger" id="confirm">Endgültig löschen</button></div>';
  document.body.append(dialog);dialog.showModal();dialog.onclose=()=>dialog.remove();
  dialog.querySelector('#keep').onclick=()=>dialog.close();
  dialog.querySelector('#confirm').onclick=()=>{dialog.close();void task(async()=>{await call('admin_delete_report',{id});state.report=null;await load();});};
}

function renderEffects(content) {
  const known=new Map(catalog.effects.map(e=>[e.id,e]));
  const numbers=new Map(state.effects.map(e=>[e.effect,e]));
  const ids=[...new Set([...numbers.keys(),...known.keys()])];
  content.innerHTML=`<div class="card"><div class="scroll"><table><thead><tr><th>Effekt</th><th>Version</th><th class="num">Bewertung</th><th class="num">Stimmen</th><th class="num">Downloads</th></tr></thead><tbody>${ids.map(id=>{const e=known.get(id),n=numbers.get(id);return `<tr><td>${esc(e?.name??id)}</td><td>${esc(e?.version??'—')}</td><td class="num">${n?.votes?Number(n.average).toLocaleString('de-DE',{minimumFractionDigits:1,maximumFractionDigits:1}):'—'}</td><td class="num">${count(n?.votes)}</td><td class="num">${count(n?.downloads)}</td></tr>`;}).join('')}</tbody></table></div></div>`;
}

function render() {
  if(state.step!=='in'){renderLogin();return;}
  root.innerHTML=`<div class="layout"><aside>${brand}<nav>${Object.entries(views).map(([id,title])=>`<button data-view="${id}" class="${state.view===id?'active':''}" ${off()}>${title}</button>`).join('')}</nav><div class="account"><p class="subtle">${esc(state.email)}</p><button id="logout" ${off()}>Abmelden</button></div></aside><main><header class="topbar"><h1>${views[state.view]}</h1><button id="refresh" ${off()}>${state.busy?'Lädt…':'Aktualisieren'}</button></header>${state.error?`<p role="alert" class="notice">${esc(state.error)}</p>`:''}<div id="content"></div></main></div>`;
  document.querySelectorAll('[data-view]').forEach(button=>button.onclick=()=>void task(async()=>{Object.assign(state,{view:button.dataset.view,before:null,cause:null,report:null});await load();}));
  $('#refresh').onclick=()=>void task(load);
  $('#logout').onclick=()=>void task(signOut);
  ({overview:renderOverview,reports:renderReports,effects:renderEffects})[state.view]($('#content'));
}

void task(afterPassword).then(()=>{if(state.step==='loading'){state.step='password';render();}});
