// The story: a lid that opens over a browser window, closes, and opens again on the app's page.
// The visitor's scrolling moves it, down and up.
if(document.documentElement.classList.contains('move')){
  const root=document.documentElement,q=s=>document.querySelector(s),qa=s=>[...document.querySelectorAll(s)];
  const story=q('.story'),stage=q('.stage'),lid=q('.stage .lid'),words=q('.words'),fix=q('.fix'),hello=q('.hello'),steps=qa('.steps li'),closed=q('.stage .closed');
  const win=q('.scene>.win'),dim=q('.dim'),lit=q('.stage .edge .lt'),blank=q('.scene .blank'),app=q('.scene .app'),url=q('.scene .url'),ptr=q('.ptr'),rip=q('.rip'),ring=q('.rip i'),skip=q('.skip');
  const tabs=Object.fromEntries(qa('.scene [data-tab]').map(e=>[e.dataset.tab,e]));
  const part=x=>Math.max(0,Math.min(1,x)),mix=(a,b,k)=>a+(b-a)*k;
  const ease=(a,b,t)=>{const k=part((t-a)/(b-a));return k*k*(3-2*k)};
  // A cubic Bézier: the lid starts gently and lands softly.
  const curve=(x1,y1,x2,y2)=>x=>{if(x<=0||x>=1)return part(x);let a=0,b=1,m;for(let i=0;i<22;i++){m=(a+b)/2;const u=1-m;3*u*u*m*x1+3*u*m*m*x2+m*m*m<x?a=m:b=m}const u=1-m;return 3*u*u*m*y1+3*u*m*m*y2+m*m*m};
  const fall=curve(.42,.04,.46,1),lift=curve(.36,.04,.4,1);
  // The four moves of the story: from, to, how much scrolling each takes (in screens), and how much of that is rest.
  const STEPS=[[0,1,.5,.12],[1.05,2.4,.75,.25],[2.5,4.1,.85,.25],[4.2,5.35,.9,.35]],END=5.35;
  const sum=STEPS.reduce((a,b)=>a+b[2],0);
  story.style.height=100*(1+sum)+'svh';
  let W,H,E,A,at={},t=0,goal=0,last=0,wait,settle,still=true;

  // Everything is measured here, once per size, never while scrolling.
  function measure(){
    W=stage.clientWidth;H=stage.clientHeight;E=lid.querySelector('.edge').getBoundingClientRect().height;A=lid.offsetHeight;
    const bar=q('.top').offsetHeight,lash=E*.15;
    at.first=Math.round(Math.min(H*.9,hello.offsetHeight+lash+Math.max(22,H*.045)));
    at.up=Math.round(Math.max(bar+E+1,bar+Math.max(...steps.map(s=>s.offsetHeight))+lash+20));
    at.shut=Math.round(H*(H<780?.93:.9));
    // The lid drapes over the window's empty title bar, and leaves the tab in sight.
    const w=win.offsetWidth,left=(W-w)/2,deep=x=>{let a=0,b=.5;for(let i=0;i<20;i++){const m=(a+b)/2,u=1-m;3*u*u*m*.225+3*u*m*m*.775+m*m*m<x/W?a=m:b=m}return 4*a*(1-a)*E};
    const plus=q('.scene .plus').offsetWidth||14,tab=q('.scene .tab').offsetWidth;
    at.win=Math.round(at.up-E+deep(Math.min(W/2,left+tab+22+plus))+3);
    at.low=Math.round(Math.max(at.win,at.first-E+deep(Math.min(W/2,left+158))-7));
    win.style.height=Math.min(H>900?840:740,H-at.win-42)+'px';
    // Headings sit in the middle of the open lid
    steps.forEach(s=>s.style.top=bar-6+Math.max(0,(at.up-lash-bar-s.offsetHeight)/2-6)+'px');
    // The ayah starts below the open lid, so none of it shows until the lid comes down
    closed.style.paddingTop=bar+'px';const ar=closed.firstElementChild,ink=ar.offsetTop+parseFloat(getComputedStyle(ar).fontSize)*.3;
    closed.style.paddingTop=bar+2*Math.max(0,at.up-ink)+'px';
    const skin=A-E,d=E*1.159;
    words.style.clipPath=`path("M0 0H${W}V${skin}C${W*.775} ${skin+d} ${W*.225} ${skin+d} 0 ${skin}Z")`;
    const b=win.getBoundingClientRect(),r=q('.scene .res li:nth-child(3) b').getBoundingClientRect();
    at.hit=[r.left-b.left+Math.min(150,r.width*.55),r.top-b.top+r.height*.6];at.from=[Math.min(b.width-60,at.hit[0]+b.width*.42),at.hit[1]+110];

  }
  const show=(e,o)=>{e.style.opacity=o;e.style.visibility=o>0?'visible':'hidden'};
  function draw(t){
    const a=lift(part((t-.02)/.98)),c=fall(part((t-2.5)/1.6)),o=lift(part((t-4.2)/1.15)),shut=c*(1-o);
    const y=t<2.5?mix(at.first,at.up,a):mix(at.up,at.shut,shut);
    lid.style.transform=`translateY(${y-A}px)`;
    // The words stay where they are; the lid uncovers and covers them.
    fix.style.transform=`translateY(${A-y}px)`;
    win.style.transform=`translateY(${mix(at.low,at.win,a)}px)`;
    dim.style.opacity=part((shut-.06)/.86);lit.style.opacity=part((shut-.62)/.3);
    show(hello,1-ease(.05,.4,t));
    show(steps[0],ease(.5,.85,t)*(1-ease(2.5,2.85,t)));
    show(steps[1],ease(4.9,5.25,t));
    closed.style.visibility=t>2.6&&t<5.35?'visible':'hidden';
    const m=ease(1.08,1.56,t),k=t>1.6&&t<1.7?.86:1;
    ptr.style.opacity=ease(1.06,1.16,t)*(1-ease(2.5,2.7,t));
    ptr.style.transform=`translate(${mix(at.from[0],at.hit[0],m)-3}px,${mix(at.from[1],at.hit[1],m)-2}px) scale(${k})`;
    const p=part((t-1.62)/.4);rip.style.opacity=p>0&&p<1?1:0;rip.style.transform=`translate(${at.hit[0]}px,${at.hit[1]}px)`;ring.style.opacity=1-p;ring.style.transform=`scale(${.3+.7*p})`;
    // The page itself is never shown. The tab changes while the lid is closed.
    blank.style.opacity=t>=1.86&&t<3.9?1:0;app.style.opacity=t>=3.9?1:0;
    const now=t<1.76?'find':t<3.9?'load':'app';for(const n in tabs)tabs[n].classList.toggle('on',n===now);
    url.classList.toggle('file',now==='app');url.lastChild.textContent=now==='find'?'google.com/search?q=easy+dinner+recipes':now==='app'?'C:/Program Files/Haya Guard/page/blocked.html':'';
    skip.classList.toggle('on',t>.7&&t<5.2);skip.classList.toggle('lit',shut>.5);
  }
  // Each step takes its share of the scrolling: first it moves, then it rests.
  const timeAt=x=>{let i=0,s=x*sum;while(i<STEPS.length-1&&s>STEPS[i][2])s-=STEPS[i++][2];const [a,b,share,rest]=STEPS[i],k=part(s/(share-rest));return k||!i?mix(a,b,k):STEPS[i-1][1]};
  const tell=now=>{
    wait=null;const dt=Math.min(.05,(now-last)/1000||.016);last=now;
    const gap=goal-t;
    // Close behind the hand while scrolling; at an even pace when it finishes a move by itself.
    const d=still?Math.sign(gap)*Math.min(Math.abs(gap),Math.abs(gap)*dt*9+.002,dt*1.7):gap*(1-Math.exp(-dt*13));
    t=Math.abs(gap)<.004?goal:t+d;
    draw(t);if(t!==goal)soon();
  };
  const soon=()=>{wait??=requestAnimationFrame(tell)};
  let top=0,room=1,before=0,way=1;
  const size=()=>{top=story.offsetTop;room=story.offsetHeight-stage.offsetHeight};
  // The lid follows the scroll both ways. When the hand stops halfway, the lid finishes its move; the page stays where it is.
  function rest(){
    if(still)return;still=true;
    const m=STEPS.findIndex(([a,b])=>goal>a&&goal<b);
    if(m>=0){const [a,b]=STEPS[m],k=(goal-a)/(b-a);goal=way>0?(k>.06?b:STEPS[m-1]?.[1]??0):(k<.94?STEPS[m-1]?.[1]??0:b)}
    soon();
  }
  function follow(){
    const y=scrollY,x=part((y-top)/room),v=timeAt(x);
    if(y!==before)way=y>before?1:-1;before=y;
    clearTimeout(settle);still=false;
    goal=x===0?0:x===1?END:way>0?Math.max(goal,v):Math.min(goal,v);
    // A long jump goes straight to a finished picture
    if(Math.abs(goal-t)>1.75){rest();t=goal}
    settle=setTimeout(rest,130);soon();
  }
  addEventListener('scroll',follow,{passive:true});
  addEventListener('resize',()=>{size();measure();follow()});
  const ready=()=>{size();measure();follow();draw(t)};
  ready();document.fonts.ready.then(ready);
}
