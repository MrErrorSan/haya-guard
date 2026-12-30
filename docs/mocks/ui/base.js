// Shared by a.html, b.html and current.html: the bar outside the window, the state, and what the controls do.
// Not app code. Each page defines draw(S), which returns the window.
const STATES={
 home:{protected:'Protected',checks:'Protected, checks open',checking:'Checking',one:'One needs repair',many:'Several need repair',repairing:'Repairing',noanswer:'Service not answering'},
 sites:{empty:'Nothing added',blocked:'Blocked, done',invalid:'Not understood',checking:'Checking to open',refused:'Refused, adult',opened:'Opened after the question'},
 reminders:{list:'List',last:'Last one can’t go off',adding:'Adding your own',added:'Own reminder added'},
 alternatives:{none:'None of your own',own:'One of your own',bad:'Address not understood'},
 settings:{ready:'Update ready, code set',latest:'Latest version, no code',code:'Setting a code',off:'A protection turned off',noanswer:'Service not answering'},
 ask:{counting:'Counting down',open:'Continue is open',code:'Guardian code',wrong:'Wrong code'},
 removal:{question:'Question',code:'With guardian code'},
 wait:{start:'Just started',later:'Later'},
 over:{over:'Wait over'},
 prompt:{private:'Private window',open:'Private, Continue open',page:'Page was closed',app:'App was closed'},
 block:{matched:'Matched to example',own:'With your own link',general:'Nothing matched'}};
const NAMES={home:'Home',sites:'Sites',reminders:'Reminders',alternatives:'Alternatives',settings:'Settings',ask:'Asking first',removal:'Removal question',wait:'Five-minute wait',over:'Wait over',prompt:'Over the browser',block:'Block page'};
const QUOTE_PICK={auto:'Usual',0:'Shortest',5:'Medium',10:'Longest',9:'Hadith, no Arabic'};
const P=new URLSearchParams(location.search);
const S={screen:STATES[P.get('screen')]?P.get('screen'):'home',theme:P.get('theme')||(matchMedia('(prefers-color-scheme:dark)').matches?'dark':'light'),size:P.get('size')||'wide',q:P.get('q')||'auto',open:0,links:[],back:'settings',what:0};
S.state=STATES[S.screen][P.get('state')]?P.get('state'):Object.keys(STATES[S.screen])[0];
const esc=t=>String(t).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'})[c]);
if(P.has('bare'))document.documentElement.classList.add('bare');
const still=P.has('still');let timer;
// Usual: 96:14 on Home and the page, 39:53 when something is being decided
const quoteFor=()=>{if(S.q!=='auto')return QUOTES[+S.q];if(S.screen==='wait')return QUOTES[[5,9,3,8,4][Math.min(4,Math.floor((300-S.left)/60))]];return QUOTES[['ask','removal','over'].includes(S.screen)?5:S.screen==='prompt'?3:0]};
const LONG=260;
function enter(){clearInterval(timer);S.left=S.screen==='wait'?(S.state==='later'?134:300):S.screen==='prompt'?(S.state==='private'?10:S.state==='open'?0:5):S.state==='counting'?10:0;
 S.last=S.state==='last'?5:-1;S.off=S.state==='last'?QUOTES.map((_,i)=>i).filter(i=>i!==5):S.screen==='reminders'?[2]:[];if(S.screen==='reminders')S.open=S.state==='last'?5:0;
 if(S.left&&!still){const end=Date.now()+S.left*1000;timer=setInterval(()=>{const l=Math.max(0,Math.ceil((end-Date.now())/1000));if(l===S.left)return;S.left=l;if(!l){clearInterval(timer);if(S.screen==='wait'){S.screen='over';S.state='over';enter()}else if(S.state==='counting'||S.state==='private')S.state='open'}render()},200)}}
function go(screen,state){S.screen=screen;S.state=state||Object.keys(STATES[screen])[0];enter();render(true)}
const opts=(o,v)=>Object.entries(o).map(([k,t])=>`<option value="${k}"${k==v?' selected':''}>${t}</option>`).join('');
function bar(){const b=document.querySelector('.mockbar');b.innerHTML=`<b>${b.dataset.name}</b>`+[['screen','Screen',NAMES],['state','State',STATES[S.screen]],['theme','Theme',{light:'Light',dark:'Dark'}],['size','Window',{wide:'920 × 680',narrow:'640 × 480'}],['q','Reminder',QUOTE_PICK]].map(([k,t,o])=>`<label>${t}<select data-k="${k}">${opts(o,S[k])}</select></label>`).join('')+`<span class="why">${b.dataset.why}</span>`;
 b.onchange=e=>{const k=e.target.dataset.k;if(k==='screen')go(e.target.value);else{S[k]=e.target.value;if(k==='state')enter();render()}}}
function render(moved){const act=document.activeElement,key=act?.closest?.('.win')&&(act.id||act.dataset.do&&act.dataset.do+(act.dataset.i||''));
 const typed={};document.querySelectorAll('.win input').forEach(i=>typed[i.id]=i.value);
 S.noquote=false;document.body.className='stage-'+S.theme;bar();const put=()=>document.querySelector('.stage').innerHTML=draw(S);put();
 // On Home the reminder is whole or not there: it makes way when faults or checks need its room
 if(S.screen==='home'&&(broken().length||S.state==='checks')&&[...document.querySelectorAll('.win .scroll')].some(x=>x.scrollHeight>x.clientHeight+1)){S.noquote=true;put()}
 if(moved!==true&&key)for(const i of document.querySelectorAll('.win input'))if(typed[i.id]&&!i.value&&i.id===key)i.value=typed[i.id];
 const next=moved===true?document.querySelector('.win [data-first]'):[...document.querySelectorAll('.win button,.win input')].find(x=>(x.id||x.dataset.do+(x.dataset.i||''))===key);(next||(moved===true||key)&&document.querySelector('.win [role=tab][aria-selected=true]'))?.focus?.({preventScroll:moved!==true});
 window.after?.(S)}
const DO={go:d=>go(d.to),keep:()=>S.screen==='ask'?go(S.back):go('settings'),
 checks:()=>{S.state=S.state==='checks'?'protected':'checks';render()},
 repair:()=>{S.state='repairing';render();clearInterval(timer);if(!still)timer=setTimeout(()=>{if(S.state==='repairing'){S.state='protected';render()}},5000)},
 block:()=>{const v=val('block');S.typed=v;S.state=/^[\w-]+(\.[\w-]+)*$/.test(v)?'blocked':'invalid';render()},
 open:()=>{if(!val('open'))return;S.state='checking';render();setTimeout(()=>{if(S.state==='checking'){S.back='sites';S.what=0;go('ask')}},1400)},
 off:d=>{S.back='settings';S.what=+d.i;go('ask')},
 next:()=>{if(S.back==='sites')go('sites','opened');else go('settings','off')},
 read:d=>{S.open=S.open===+d.i&&!S.reader?-1:+d.i;render()},
 show:d=>{const i=+d.i,on=!S.off.includes(i);if(on&&S.off.length===QUOTES.length-1){S.last=i}else{S.last=-1;S.off=on?[...S.off,i]:S.off.filter(x=>x!==i)}render()},
 adding:()=>{S.state=S.state==='adding'?'list':'adding';render()},add:()=>{S.state='added';render()},
 addlink:()=>{S.state=val('laddr').includes('.')?'own':'bad';render()},unlink:()=>{S.state='none';render()},
 code:()=>{S.state='code';render()},setcode:()=>{S.state='ready';render()},uncode:()=>{S.back='settings';S.what=3;go('ask')},
 leave:()=>go('removal'),yes:()=>go('wait'),none:()=>{}};
const val=id=>document.getElementById(id)?.value.trim()||'';
document.addEventListener('click',e=>{const b=e.target.closest('.win [data-do]');if(b&&!b.disabled)DO[b.dataset.do](b.dataset)});
document.addEventListener('submit',e=>{e.preventDefault();DO[e.target.dataset.submit]?.(e.target.dataset)});
document.addEventListener('keydown',e=>{if(e.key==='Escape'&&['ask','removal','wait','over'].includes(S.screen))DO.keep();
 const n=e.target.closest?.('[role=tablist]');if(n&&/^Arrow/.test(e.key)){const t=[...n.children],i=t.indexOf(e.target)+(/Down|Right/.test(e.key)?1:-1);if(t[i]){DO.go(t[i].dataset);document.querySelector('[role=tab][aria-selected=true]').focus()}e.preventDefault()}});
addEventListener('DOMContentLoaded',()=>{enter();render()});

// ---------- words: app/ui/text.slint, with the changes listed in AUDIT.md
const CHECKS=[['Adult sites','Blocked in every app on this PC'],['Search','Safe search stays on'],['Other apps','They follow the same protection'],['Open pages','Checked as you browse. Nothing is recorded'],['Self-repair','Anything that changes is put back']];
const ASKS='Haya Guard asks for it before anyone turns protection off or removes it';
// What a row says while it needs repair: what is wrong, and nothing about what that allows
const WRONG=['Its setting isn’t in place','Safe search isn’t set in every browser','A setting for other apps is missing','The check of open pages isn’t running','The regular repair isn’t set up'];
const W={
 home:{protected:['You’re protected','Every check is on.'],checks:['You’re protected','Every check is on.'],checking:['Checking protection…','This takes a moment.'],one:['One check needs repair','The rest is on. Haya Guard repairs itself within a few minutes.'],many:['3 checks need repair','The rest is on. Haya Guard repairs itself within a few minutes.'],repairing:['Repairing…','This can take a few minutes. You can close this window.'],noanswer:['Haya Guard isn’t answering','What was set up stays in place. Haya Guard starts again by itself within a few minutes.']},
 ask:['Do you want to open this?','Turn off the private window question?','Turn off closing apps that hide browsing?','Remove the guardian code?','Turn off automatic updates?']};
const broken=()=>({one:[3],many:[1,2,3],repairing:[3],noanswer:[]})[S.state]||[];
const mm=()=>Math.floor(S.left/60)+':'+String(S.left%60).padStart(2,'0');
const btn=(t,act,o={})=>`<button type="${o.submit?'submit':'button'}" class="btn${o.pri?' pri':''}" ${act?`data-do="${act}"`:''}${o.i!=null?` data-i="${o.i}"`:''}${o.first?' data-first':''}${o.off?' disabled':''}>${t}</button>`;
const sw=(on,act,i,label)=>`<button type="button" class="sw" role="switch" aria-checked="${on}" aria-label="${esc(label)}" data-do="${act}" data-i="${i}"></button>`;
const caption=()=>`<div class="cap"><img src="../site/assets/${S.theme==='dark'||window.darkCap?'logo-on-dark':'logo'}.svg" alt=""><span>Haya Guard</span><svg viewBox="0 0 46 32"><path d="M18 16.5h10"/></svg><svg viewBox="0 0 46 32"><rect x="18.5" y="11.5" width="9" height="9" rx="1.5"/></svg><svg viewBox="0 0 46 32"><path d="M18 11l10 10M28 11l-10 10"/></svg></div>`;
// Size follows length, as QuoteText does today, with more steps
const quote=(q,k=1)=>{const a=q.ar.length,e=q.en.length,n=S.size==='narrow'?.82:1,ar=(a>LONG?22:a>150?28:a>70?33:44)*(a>LONG?1:n*k),en=(q.ar?(a>LONG?15:a>70?16:19):e>150?20:24)*(q.ar?1:n);
 return `<div class="quote${a>LONG?' long':''}" style="--ar:${Math.max(21,Math.round(ar))}px;--en:${Math.round(en)}px">${q.ar?`<p class="ar" lang="ar" dir="rtl">${q.ar}</p>`:''}<p class="en">${esc(q.en)}</p><p class="ref">${esc(q.ref)}</p></div>`};
const field=(id,label,button,act,help,kind='',o={})=>`<form class="f" data-submit="${act}"><label class="h2x" for="${id}">${label}</label><input id="${id}" autocomplete="off" spellcheck="false" ${o.secret?'type="password"':''} value="${esc(o.value||'')}" aria-describedby="${id}h">${button}<p class="help ${kind}" id="${id}h" role="status">${help}</p></form>`;
const blockForm=()=>{const s=S.state;return field('block','Site or word',btn('Block','',{pri:1,submit:1}),'block',s==='blocked'?'Blocked. Pages that are already open can take a moment.':s==='invalid'?'That doesn’t look right. Check the spelling and try again.':'For example game.com',s==='blocked'?'good':s==='invalid'?'bad':'',{value:s==='invalid'?S.typed||'game,com':''})};
const openForm=()=>{const s=S.state;return field('open','Site or word to open',btn(s==='checking'?'Checking…':'Check and open','',{submit:1,off:s==='checking'}),'open',s==='refused'?'This stays blocked, because it has adult content.':s==='opened'?'Opened. It can take a minute to work.':s==='checking'?'This can take a few seconds.':'It is checked first. Adult sites always stay blocked.',s==='opened'?'good':s==='refused'?'bad':'',{value:s==='checking'?'library.com':''})};
const counts=()=>S.state==='empty'||S.state==='invalid'?'You haven’t added any.':'You added 3 sites and 2 words.';
const addForm=(pre)=>`<form class="fx" data-submit="add"><label for="${pre}t">Words that help you</label><input id="${pre}t" autocomplete="off" data-first><label for="${pre}s">Where they come from</label><input id="${pre}s" autocomplete="off"><div class="acts">${btn('Add','',{pri:1,submit:1})}${btn('Cancel','adding')}</div></form>`;
const linkForm=()=>`<form class="fx two" data-submit="addlink"><div><label for="lname">Name</label><input id="lname" autocomplete="off" value="${S.state==='bad'?'My library':''}"></div><div><label for="laddr">Address</label><input id="laddr" autocomplete="off" value="${S.state==='bad'?'my library':''}"></div>${btn('Add','',{submit:1,pri:1})}<p class="help ${S.state==='bad'?'bad':S.state==='own'?'good':''}" role="status">${S.state==='bad'?'That doesn’t look right. Check the address and try again.':S.state==='own'?'Added.':'For example My library, library.com'}</p></form>`;
const row=(t,d,end='')=>`<div class="row"><div>${t}${d?`<p class="m s">${d}</p>`:''}</div>${end}</div>`;
const protection=()=>row('Ask before a private window',S.state==='off'&&S.what<2?'<b role="status">It’s off. You can turn it back on at any time.</b>':'Asks about your intention first',sw(!(S.state==='off'&&S.what<2),'off',1,'Ask before a private window'))+row('Close apps that hide browsing','Keeps protection working in every app',sw(true,'off',2,'Close apps that hide browsing'));
const updates=()=>row('Haya Guard 0.1.4',S.state==='ready'?'Version 0.1.5 is ready. It is installed the next time this PC restarts.':'You have the latest version.',S.state==='ready'?btn('Update now','none'):btn('Check now','none'))+row('Update automatically','Once a week, installed when this PC restarts',sw(true,'off',4,'Update automatically'));
const code=()=>S.state==='code'?field('gcode','New code, at least 4 characters',btn('Set code','',{pri:1,submit:1}),'setcode','Write it down somewhere safe. It can’t be shown again.','',{secret:1}):S.state==='ready'?row('A code is set',ASKS,btn('Remove code','uncode')):row('No code yet','For parents, or a friend you trust. '+ASKS,btn('Set up a code','code'));
const removal=()=>row('Remove Haya Guard','Puts this PC back as it was before',btn('Uninstall','leave'));
// The question, its words and its buttons. Keeping is always first and primary.
const question=()=>{const k=S.screen,s=S.state,codeOn=s==='code'||s==='wrong';
 const t=k==='ask'?[W.ask[S.what],'What is your intention? Take a moment before you decide.']:k==='removal'?['Are you doing this with a good intention?','Removing Haya Guard ends all protection and puts this PC back as it was before.']:k==='wait'?['Take five minutes','Step away for a moment. You stay protected until you confirm. Closing this window cancels.']:k==='over'?['The wait is over','Do you still want to remove it?']:s==='page'?['That page was closed','Take a short break and come back to something better.']:s==='app'?['An app was closed','It doesn’t work together with your protection.']:['What is your intention for this private window?','Take a moment before you go on. Your answer stays with you.'];
 const n=S.left>0,cont=btn(n?`Continue (${S.left})`:'Continue',k==='ask'?'next':'none',{off:n||codeOn});
 const b=k==='ask'?btn('Keep it as it is','keep',{pri:1,first:1})+cont:k==='removal'?btn('No, keep Haya Guard','keep',{pri:1,first:1})+btn('Yes, I have a good intention','yes',{off:codeOn}):k==='wait'?btn('Keep Haya Guard','keep',{pri:1,first:1}):k==='over'?btn('Keep Haya Guard','keep',{pri:1,first:1})+btn('Remove now','none'):s==='page'||s==='app'?btn(n?`Close (${S.left})`:'Close','none',{pri:1,off:n}):btn('Close the window','none',{pri:1,first:1})+cont;
 return {title:t[0],detail:t[1],buttons:b,code:codeOn?`<div class="codef"><label for="acode">Guardian code</label><input id="acode" type="password" value="${s==='wrong'?'0000':''}"><p class="help ${s==='wrong'?'bad':''}" role="status">${s==='wrong'?'That code isn’t right.':''}</p></div>`:''}};
const places=()=>{const g=ALTERNATIVES.find(x=>x.id==='general'),m=ALTERNATIVES.find(x=>x.id==='example');return[...(S.state==='own'?[{title:'Your own suggestions',links:[['My library','https://library.com/','']]}]:[]),...(S.state==='general'?[]:[m]),g]};
