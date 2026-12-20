const T={ru:{overview:"Обзор",procs:"Процессы",game:"Игровой режим",settings:"Настройки",history:"Нагрузка за 3 минуты",disk:"Диски",net:"Сеть",ping:"Пинг",top:"Кто грузит систему",
 close:"Закрыть",closing:"Закрываю...",force:"Принудительно",sure:"Точно?",sys:"Системный",closed:"Закрыто",fail:"Не удалось закрыть",still:"Не закрылось. Возможно, ждёт сохранения",
 ok:"Всё спокойно",okd:"Явных причин для тормозов нет",ram:"Память почти забита",ramd:"Больше всего занимает",cpu:"Процессор перегружен",cpud:"Больше всего грузит",
 hot:"Перегрев",hotd:"Проверь охлаждение и закрой тяжёлые программы",gpu:"Видеокарта на пределе",gpud:"В игре это нормально",
 notemp:"Нет данных, см. раздел Kern",nogpu:"Нет данных",threads:"потоков",gb:"ГБ",nt:"Kern: перегрев",
 gamed:"Отметь программы, которые мешают играть. Kern попросит их закрыться, принудительно ничего не убивает.",run:"Включить игровой режим",pick:"Ничего не отмечено",off:"не запущено",
 general:"Основное",lang:"Язык",tcpu:"Уведомлять при CPU, °C",tgpu:"Уведомлять при GPU, °C",corner:"Положение",opacity:"Прозрачность",c:["Сверху слева","Сверху справа","Снизу слева","Снизу справа"],
  
 hw:"Комплектующие",hwq:"Проверить комплектующие?",hwd:"Kern определит процессор, видеокарту и оперативную память. Занимает пару секунд, данные никуда не отправляются.",scan:"Проверить",later:"Позже",done:"Готово",scanning:"Проверяю...",hwfail:"Не удалось определить. Попробуй ещё раз",none:"Проверка ещё не проводилась"},
en:{overview:"Overview",procs:"Processes",game:"Game mode",settings:"Settings",history:"Load, last 3 minutes",disk:"Disks",net:"Network",ping:"Ping",top:"Top consumers",
 close:"Close",closing:"Closing...",force:"Force end",sure:"Sure?",sys:"System",closed:"Closed",fail:"Could not close",still:"Still running. It may be waiting for you to save",
 ok:"All clear",okd:"No obvious cause of lag",ram:"Memory is almost full",ramd:"Biggest user:",cpu:"CPU is overloaded",cpud:"Heaviest app:",
 hot:"Overheating",hotd:"Check cooling and close heavy apps",gpu:"GPU is maxed out",gpud:"Normal in a game",
 notemp:"No data, see the Kern page",nogpu:"No data",threads:"threads",gb:"GB",nt:"Kern: overheating",
 gamed:"Pick the apps that get in the way. Kern asks them to close and never force-kills here.",run:"Start game mode",pick:"Nothing selected",off:"not running",
 general:"General",lang:"Language",tcpu:"Alert at CPU, °C",tgpu:"Alert at GPU, °C",corner:"Position",opacity:"Opacity",c:["Top left","Top right","Bottom left","Bottom right"],
  
 hw:"Hardware",hwq:"Check your hardware?",hwd:"Kern will detect your CPU, GPU and RAM. Takes a couple of seconds, nothing is sent anywhere.",scan:"Check",later:"Later",done:"Done",scanning:"Checking...",hwfail:"Detection failed. Try again",none:"Not checked yet"}};
const get=(k,d)=>{try{const v=localStorage.getItem(k);return v==null?d:JSON.parse(v)}catch{return d}};
const set=(k,v)=>{try{localStorage.setItem(k,JSON.stringify(v))}catch{}};
const $=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)],tauri=window.__TAURI__;
const G=2**30,calls=window.__calls=[];
const invoke=async(c,a)=>{if(tauri)return tauri.core.invoke(c,a);calls.push([c,a]);
 if(c=="detect_hardware")return{cpu:"AMD Ryzen 7 7800X3D",threads:16,ram:32*G,gpus:["NVIDIA GeForce RTX 4070"],os:"Windows 11 Pro"};
 if(c=="core_status")return{connected:true,admin:false,task:false,driver:false};if(c=="check_update")return{version:"0.3.0",notes:"Добавлено\n- Свой драйвер\n\nУлучшено\n- Обновления"};
 if(c=="benchmark")return{cpu_single:812,cpu_multi:9140,ram_gbs:21.4,disk_mbs:1830};
 if(c=="close_app")return a.force?"closed":a.name=="Code.exe"?"running":"closed";return null};
let lang=get("lang","ru"),last=null,series="cpu",hw=get("hw",null),game=get("game",[]);
let hud=Object.assign({corner:"tl",opacity:82,cpu:true,gpu:true,ram:true,ping:false},get("hud",{}));
Object.assign(T.ru,{bench:"Бенчмарк",benchd:"Около 6 секунд. Закрой тяжёлые программы, иначе цифры будут ниже. Диск измеряется записью временного файла 256 МБ, он сразу удаляется.",benchrun:"Запустить",benching:"Измеряю...",benchfail:"Бенчмарк не удался",b:["CPU, одно ядро","CPU, все ядра","Память, копирование","Диск, запись"],
 hotkey:"Горячая клавиша",press:"Нажми сочетание...",keyfail:"Это сочетание занято",autohud:"Включать HUD, когда запущена игра",edit:"Настроить дашборд",editdone:"Готово",up_:"Выше",down_:"Ниже",hide:"Скрыть",unhide:"Показать"});
Object.assign(T.en,{bench:"Benchmark",benchd:"About 6 seconds. Close heavy apps first. Disk is measured by writing a 256 MB temp file, deleted right after.",benchrun:"Run",benching:"Measuring...",benchfail:"Benchmark failed",b:["CPU, single core","CPU, all cores","Memory, copy","Disk, write"],
 hotkey:"Hotkey",press:"Press a combination...",keyfail:"That combination is taken",autohud:"Show HUD when a game is running",edit:"Edit dashboard",editdone:"Done",up_:"Up",down_:"Down",hide:"Hide",unhide:"Show"});
Object.assign(T.ru,{tag:"Монитор ПК для Windows",aboutd:"Нагрузка, температуры, FPS и причины тормозов в одном окне. Всё считается на твоём компьютере, данные никуда не отправляются. Единственный сетевой запрос: проверка обновлений на GitHub.",
 upd:"Обновления",updok:"Установлена последняя версия",updnew:"Доступна версия",updcheck:"Проверить",updgo:"Обновить",updbusy:"Загрузка...",updfail:"Не удалось проверить обновления",updbad:"Не удалось обновить",
  links:"Ссылки",open:"Открыть",rel:"Релизы",bug:"Сообщить об ошибке",drvfail:"Не удалось запустить установку драйвера",drvsig:"Windows не принял подпись драйвера. Нужен тестовый режим подписи, см. README",drvstart:"Драйвер не запустился",drvmiss:"Файл драйвера не найден",drvon:"Установлен",elevfail:"Запрос прав отменён"});
Object.assign(T.en,{tag:"PC monitor for Windows",aboutd:"Load, temperatures, FPS and the reasons for lag in one window. Everything is computed on your PC and nothing is sent anywhere. The only network request is the update check on GitHub.",
 upd:"Updates",updok:"You have the latest version",updnew:"Version available:",updcheck:"Check",updgo:"Update",updbusy:"Downloading...",updfail:"Could not check for updates",updbad:"Update failed",
  links:"Links",open:"Open",rel:"Releases",bug:"Report a bug",drvfail:"Could not start the driver installer",drvsig:"Windows rejected the driver signature. Test-signing mode is required, see README",drvstart:"The driver did not start",drvmiss:"Driver file not found",drvon:"Installed",elevfail:"Elevation cancelled"});
T.ru.admin0="Нужны права администратора: Настройки > Kern";T.en.admin0="Administrator rights needed: open the Kern page";
T.ru.fpsd="Свой счётчик, ничего скачивать не нужно. Работает с правами администратора (раздел Kern).";T.en.fpsd="Built-in counter, nothing to download. Needs administrator rights (Kern page).";
Object.assign(T.ru,{missing:"Ядро Kern не найдено",admin:"Для FPS ядру нужны права администратора (раздел Kern)",core:"Ядро Kern",corest:"Состояние",coreon:"Работает",coreoff:"Не запущено",coreadmin:"Работает, администратор",
 coreadm:"Права администратора",coreadmb:"Запустить с правами",coreauto:"Запускать ядро с Windows",coreautod:"Один запрос UAC, дальше без вопросов",drv:"Драйвер KCPUTemp",drvd:"Экспериментальный. Точная температура CPU. Windows загрузит его только с доверенной подписью, см. README",drvrun:"Установить",
 cored:"Ядро kern-core входит в Kern и считает FPS и температуру. Без драйвера температура берётся из термозон Windows и может быть температурой платы, а не процессора. Это видно в карточке CPU.",zone:"Термозона платы",updnone:"Нового нет",notes:"Что нового"});
Object.assign(T.en,{missing:"Kern core not found",admin:"The core needs administrator rights for FPS (Kern page)",core:"Kern core",corest:"Status",coreon:"Running",coreoff:"Not running",coreadmin:"Running, administrator",
 coreadm:"Administrator rights",coreadmb:"Restart elevated",coreauto:"Start the core with Windows",coreautod:"One UAC prompt, no questions after that",drv:"KCPUTemp driver",drvd:"Experimental. Exact CPU temperature. Windows loads it only with a trusted signature, see README",drvrun:"Install",
 cored:"kern-core ships inside Kern and computes FPS and temperature. Without the driver, temperature comes from Windows thermal zones and may be the board, not the CPU. The CPU card says so.",zone:"Board thermal zone",updnone:"Nothing new",notes:"What is new"});
const t=k=>T[lang][k],hist={cpu:[],gpu:[],ram:[]},icons={},states={};
const el=(tag,cls,text)=>{const e=document.createElement(tag);if(cls)e.className=cls;if(text!=null)e.textContent=text;return e};
function toast(m){const e=$("#toast");e.textContent=m;e.classList.add("on");clearTimeout(e.t);e.t=setTimeout(()=>e.classList.remove("on"),2600)}
function config(){const c=+$("#tcpu").value||90,g=+$("#tgpu").value||85;set("tcpu",c);set("tgpu",g);invoke("set_config",{cpuLimit:c,gpuLimit:g,title:t("nt")})}
$("#cards").innerHTML=[["cpu","CPU",true],["gpu","GPU",true],["ram","RAM",false]].map(([id,n,temp])=>`<div class="card" id="${id}"><div class="top"><span class="label">${n}</span></div>
<div class="row"><div class="val"><span class="n">0</span><small>%</small></div>${temp?'<div class="ring"><svg viewBox="0 0 40 40"><circle class="track" cx="20" cy="20" r="17" pathLength="100" stroke-dasharray="75 100"/><circle class="fill" cx="20" cy="20" r="17" pathLength="100" style="stroke-dashoffset:75"/></svg><span>--</span></div>':'<div class="ring" style="visibility:hidden"></div>'}</div><div class="sub"></div></div>`).join("");
function count(e,to){cancelAnimationFrame(e.raf);const from=+e.textContent,t0=performance.now();
 const step=n=>{const p=Math.min(1,(n-t0)/500);e.textContent=Math.round(from+(to-from)*(1-(1-p)**3));if(p<1)e.raf=requestAnimationFrame(step)};e.raf=requestAnimationFrame(step)}
function card(id,v,sub,temp,limit){const c=$("#"+id);count(c.querySelector(".n"),Math.round(v||0));c.querySelector(".sub").textContent=sub||"";
 c.classList.toggle("danger",temp!=null&&temp>=limit);c.classList.toggle("warn",temp!=null&&temp>=limit-10&&temp<limit);
 const f=c.querySelector(".fill");if(f){f.style.strokeDashoffset=75-75*Math.min(temp||0,110)/110;f.style.visibility=temp==null?"hidden":"";c.querySelector(".ring span").textContent=temp==null?"--":Math.round(temp)+"°"}}
function plot(){const h=hist[series],d=h.map((y,i)=>(i?"L":"M")+(i*100/119).toFixed(2)+" "+(99-y*.98).toFixed(1)).join("");
 $("#plot .line").setAttribute("d",d);$("#plot .area").setAttribute("d",h.length>1?d+`L${((h.length-1)*100/119).toFixed(2)} 100L0 100Z`:"")}
$("#plot").onmousemove=e=>{const r=e.currentTarget.getBoundingClientRect(),h=hist[series],i=Math.round((e.clientX-r.left)/r.width*119),c=$("#plot .cursor");
 if(h[i]==null){c.style.opacity=0;$("#tip").textContent="";return}c.style.opacity=.6;c.style.left=i/119*100+"%";$("#tip").textContent=series.toUpperCase()+"  "+Math.round(h[i])+"%  ·  -"+Math.round((h.length-1-i)*1.5)+" s"};
$("#plot").onmouseleave=()=>{$("#plot .cursor").style.opacity=0;$("#tip").textContent=""};
const speed=b=>b>1048576?(b/1048576).toFixed(1)+" MB/s":Math.round(b/1024)+" KB/s";
function icon(box,p){box.textContent=p.name[0].toUpperCase();if(!p.path)return;
 icons[p.path]??=invoke("app_icon",{path:p.path}).catch(()=>null);
 icons[p.path].then(src=>{if(!src)return;const i=new Image();i.src=src;box.replaceChildren(i)})}
const rows=new Map();
function btn(b,name){const s=states[name];b.textContent=t(s=="closing"?"closing":s=="sure"?"sure":s=="running"?"force":"close");b.disabled=s=="closing";b.classList.toggle("danger",s=="sure"||s=="running")}
function renderProcs(){const box=$("#rows"),names=new Set(last.procs.map(p=>p.name));
 for(const [n,r] of rows)if(!names.has(n)){r.remove();rows.delete(n);delete states[n]}
 const frozen=Object.keys(states).length>0;
 for(const p of last.procs){let r=rows.get(p.name);
  if(!r){r=el("div","proc");r.append(el("div","ico"),el("div","nm",p.name),el("div"),el("div"),el("button"));icon(r.children[0],p);r.lastChild.onclick=()=>act(p.name);rows.set(p.name,r);box.append(r)}
  r.children[2].textContent=p.cpu.toFixed(1)+"%";r.children[3].textContent=(p.ram/G).toFixed(1)+" "+t("gb");
  if(p.protected){r.lastChild.textContent=t("sys");r.lastChild.disabled=true}else btn(r.lastChild,p.name);
  if(!frozen)box.append(r)}}
async function act(name){const s=states[name];
 if(!s){states[name]="sure";renderProcs();setTimeout(()=>{if(states[name]=="sure"){delete states[name];renderProcs()}},3000);return}
 const force=s=="running";states[name]="closing";renderProcs();
 try{const r=await invoke("close_app",{name,force});
  if(r=="closed"){delete states[name];toast(t("closed")+": "+name)}
  else{states[name]="running";toast(t("still"));setTimeout(()=>{if(states[name]=="running"){delete states[name];renderProcs()}},8000)}
 }catch{delete states[name];toast(t("fail")+": "+name)}
 renderProcs()}
function renderGame(){const box=$("#gamelist"),live=new Set((last?.procs||[]).filter(p=>!p.protected).map(p=>p.name)),names=[...new Set([...game,...live])].sort();
 const key=lang+JSON.stringify(names.map(n=>[n,live.has(n)]));
 if(box.dataset.k!=key){box.dataset.k=key;box.replaceChildren(...names.map(n=>{const l=el("label","field"),i=el("input");i.type="checkbox";i.checked=game.includes(n);
  i.onchange=()=>{game=i.checked?[...game,n]:game.filter(x=>x!=n);set("game",game);renderGame()};l.append(el("span","",n+(live.has(n)?"":"  ("+t("off")+")")),i);return l}))}
 const b=$("#gamerun");if(!b.busy){b.textContent=t(game.length?"run":"pick");b.disabled=!game.length}}
$("#gamerun").onclick=async()=>{const b=$("#gamerun");b.busy=b.disabled=true;b.textContent=t("closing");
 const res=await Promise.all(game.map(name=>invoke("close_app",{name,force:false}).catch(()=>"error")));
 b.busy=false;renderGame();toast(t("closed")+": "+res.filter(r=>r=="closed").length+" / "+res.length)};
let game_=null,misses=0,hudByUs=false;
async function watchGame(g){if(!$("#autohud").checked)g=null;
 if(g){misses=0;if(!game_){game_=g;hudByUs=!(await invoke("set_overlay",{on:true}))}}
 else if(game_&&++misses>=4){game_=null;if(hudByUs)invoke("set_overlay",{on:false});hudByUs=false}}
function render(s,push=true){last=s;if(push)watchGame(s.game);const lc=+$("#tcpu").value,lg=+$("#tgpu").value,rp=s.ram_total?s.ram_used/s.ram_total*100:0,g=b=>(b/G).toFixed(1);
 if(push)for(const [k,v] of [["cpu",s.cpu],["gpu",s.gpu],["ram",rp]]){hist[k].push(v||0);if(hist[k].length>120)hist[k].shift()}
 card("cpu",s.cpu,s.cpu_temp==null?t("notemp"):(s.cpu_temp_src=="zone"?t("zone")+" · ":"")+(hw?.cpu||s.threads+" "+t("threads")),s.cpu_temp,lc);
 card("gpu",s.gpu,s.gpu==null&&s.gpu_temp==null?t("nogpu"):(s.gpu_name||hw?.gpus?.join(", ")),s.gpu_temp,lg);
 card("ram",rp,`${g(s.ram_used)} / ${g(s.ram_total)} ${t("gb")}`,null,0);
 plot();
 const dk=$("#disks");if(dk.children.length!=s.disks.length)dk.replaceChildren(...s.disks.map(()=>{const d=el("div","disk");d.append(el("span"),el("div","meter"));d.lastChild.append(el("i"));return d}));
 s.disks.forEach((d,i)=>{const n=dk.children[i];n.firstChild.textContent=`${d.name}   ${Math.round(d.used/G)} / ${Math.round(d.total/G)} ${t("gb")}`;n.querySelector("i").style.transform=`scaleX(${d.used/d.total})`});
 $("#down").textContent="↓ "+speed(s.down);$("#up").textContent="↑ "+speed(s.up);$("#ping").textContent=s.ping?s.ping+" ms":"--";
 const byC=[...s.procs].sort((a,b)=>b.cpu-a.cpu)[0],byR=[...s.procs].sort((a,b)=>b.ram-a.ram)[0];
 let d=["",t("ok"),t("okd")];
 if((s.cpu_temp!=null&&s.cpu_temp>=lc)||(s.gpu_temp!=null&&s.gpu_temp>=lg))d=["danger",t("hot"),t("hotd")];
 else if(rp>85&&byR)d=["warn",t("ram"),`${t("ramd")} ${byR.name}, ${g(byR.ram)} ${t("gb")}`];
 else if(s.cpu>85&&byC)d=["warn",t("cpu"),`${t("cpud")} ${byC.name}, ${Math.round(byC.cpu)}%`];
 else if(s.gpu>95)d=["warn",t("gpu"),t("gpud")];
 $("#diag").className="diag "+d[0];$("#diag b").textContent=d[1];$("#diag span").textContent=d[2];
 renderProcs();renderGame()}
function renderHw(){$("#hwinfo").innerText=hw?[hw.cpu+"  ·  "+hw.threads+" "+t("threads"),...hw.gpus,Math.round(hw.ram/G)+" "+t("gb")+" RAM",hw.os].join("\n"):t("none");
 $("#hwbody").innerText=hw?$("#hwinfo").innerText:t("hwd")}
async function scan(){const bs=[$("#scan"),$("#rescan")];bs.forEach(b=>{b.disabled=true;b.textContent=t("scanning")});
 try{hw=await invoke("detect_hardware");set("hw",hw);set("seen",true);renderHw();$("#later").textContent=t("done")}catch{toast(t("hwfail"))}
 bs.forEach(b=>{b.disabled=false;b.textContent=t("scan")})}
$("#scan").onclick=$("#rescan").onclick=scan;
$("#later").onclick=()=>{set("seen",true);$("#modal").hidden=true};
function saveHud(){set("hud",hud);$$("#corners button").forEach((b,i)=>{b.classList.toggle("on",b.dataset.c==hud.corner);b.textContent=t("c")[i]});invoke("place_hud",{corner:hud.corner})}
$$("#corners button").forEach(b=>b.onclick=()=>{hud.corner=b.dataset.c;saveHud()});
$$("[data-m]").forEach(i=>{i.checked=hud[i.dataset.m];i.onchange=()=>{hud[i.dataset.m]=i.checked;saveHud()}});
$("#opacity").value=hud.opacity;$("#opacity").oninput=e=>{hud.opacity=+e.target.value;set("hud",hud)};
async function fps(on){try{await invoke("set_fps",{on});set("fps",on)}catch(e){$("#fps").checked=false;set("fps",false);toast(t(/missing|core/.test(String(e))?"missing":"admin"))}}
$("#fps").checked=get("fps",false);$("#fps").onchange=e=>fps(e.target.checked);if($("#fps").checked)fps(true);
let page_="overview";
function show(v){page_=v;$$(".view").forEach(s=>s.hidden=s.id!="v-"+v);$$("nav [data-view]").forEach(b=>b.classList.toggle("on",b.dataset.view==v))}
$$("nav [data-view]").forEach(b=>b.onclick=()=>show(b.dataset.view));
$$("[data-win]").forEach(b=>b.onclick=()=>invoke("window_action",{action:b.dataset.win}));
let compact=false;
$("#compact").onclick=()=>{compact=!compact;document.body.classList.toggle("compact",compact);show("overview");invoke("set_compact",{on:compact})};
$("#hud").onclick=()=>invoke("toggle_overlay");
let layout=get("layout",{order:["diag","cards","chart","minis"],off:[]}),editing=false;
function applyLayout(){const box=$("#blocks");box.classList.toggle("editing",editing);$("#edit").textContent=t(editing?"editdone":"edit");
 layout.order.forEach((id,i)=>{const b=box.querySelector(`[data-b=${id}]`);box.append(b);b.classList.toggle("off",layout.off.includes(id));b.querySelector(".ctl")?.remove();
  const c=el("div","ctl"),mk=(k,fn,dis)=>{const x=el("button","",t(k));x.disabled=!!dis;x.onclick=()=>{fn();set("layout",layout);applyLayout()};c.append(x)},
  move=d=>()=>{const o=layout.order;[o[i],o[i+d]]=[o[i+d],o[i]]};
  mk("up_",move(-1),i==0);mk("down_",move(1),i==layout.order.length-1);
  mk(layout.off.includes(id)?"unhide":"hide",()=>{layout.off=layout.off.includes(id)?layout.off.filter(x=>x!=id):[...layout.off,id]});b.prepend(c)})}
$("#edit").onclick=()=>{editing=!editing;applyLayout()};
let hotkey=get("hotkey","ctrl+shift+k"),capturing=false;
const keyLabel=()=>{$("#hotkey").textContent=capturing?t("press"):hotkey.split("+").map(k=>k[0].toUpperCase()+k.slice(1)).join(" + ")};
$("#hotkey").onclick=()=>{capturing=true;keyLabel()};
addEventListener("keydown",async e=>{if(!capturing)return;e.preventDefault();
 if(e.code=="Escape"){capturing=false;keyLabel();return}
 const m=/^(?:Key([A-Z])|Digit(\d)|(F\d{1,2}))$/.exec(e.code);if(!m)return;
 const mods=[e.ctrlKey&&"ctrl",e.altKey&&"alt",e.shiftKey&&"shift"].filter(Boolean);
 if(!mods.length&&!m[3])return;
 const combo=[...mods,(m[1]||m[2]||m[3]).toLowerCase()].join("+");capturing=false;
 try{await invoke("set_hotkey",{combo});hotkey=combo;set("hotkey",combo)}catch{toast(t("keyfail"))}
 keyLabel()});
if(hotkey!="ctrl+shift+k")invoke("set_hotkey",{combo:hotkey}).catch(()=>{hotkey="ctrl+shift+k";keyLabel()});
$("#autohud").checked=get("autohud",true);$("#autohud").onchange=e=>set("autohud",e.target.checked);
$("#benchrun").onclick=async()=>{const b=$("#benchrun");b.disabled=true;b.textContent=t("benching");
 try{const r=await invoke("benchmark"),v=[r.cpu_single.toFixed(0)+" Mops/s",r.cpu_multi.toFixed(0)+" Mops/s",r.ram_gbs.toFixed(1)+" GB/s",r.disk_mbs.toFixed(0)+" MB/s"];
  $("#benchout").replaceChildren(...v.map((x,i)=>{const f=el("div","field");f.append(el("span","",t("b")[i]),el("span","",x));return f}))
 }catch{toast(t("benchfail"))}
 b.disabled=false;b.textContent=t("benchrun")};
let upd=null;
async function checkUpd(){const b=$("#updbtn"),x=$("#updtext"),n=$("#updnotes");b.disabled=true;
 try{upd=await invoke("check_update");x.textContent=upd?t("updnew")+" "+upd.version:t("updok");b.textContent=t(upd?"updgo":"updcheck");
  n.hidden=!(upd&&upd.notes);n.textContent=upd?.notes||""}
 catch{upd=null;x.textContent=t("updfail");b.textContent=t("updcheck")}b.disabled=false}
$("#updbtn").onclick=async()=>{if(!upd)return checkUpd();const b=$("#updbtn");b.disabled=true;b.textContent=t("updbusy");
 try{await invoke("install_update")}catch{toast(t("updbad"));b.disabled=false;b.textContent=t("updgo")}};
async function coreState(){const c=await invoke("core_status");if(!c)return;
 $("#corest").textContent=!c.connected?t("coreoff"):c.admin?t("coreadmin"):t("coreon");
 $("#coreadm").disabled=!c.connected||c.admin;$("#coreauto").classList.toggle("on",!!c.task);$("#drvbtn").disabled=!!c.driver;$("#drvbtn").textContent=t(c.driver?"drvon":"drvrun")}
$("#coreadm").onclick=async()=>{try{await invoke("core_elevate")}catch{toast(t("elevfail"))}setTimeout(coreState,2500)};
$("#coreauto").onclick=async e=>{const on=!e.currentTarget.classList.contains("on");try{await invoke("core_autostart",{on})}catch{toast(t("elevfail"))}setTimeout(coreState,2500)};
setInterval(()=>{if(page_=="about")coreState()},3000);
$("#drvbtn").onclick=()=>invoke("install_driver").then(()=>setTimeout(coreState,2500)).catch(e=>toast(t({sig:"drvsig",start:"drvstart",missing:"drvmiss"}[String(e)]||"drvfail")));
$$("[data-link]").forEach(b=>b.onclick=()=>invoke("open_link",{which:b.dataset.link}));
(async()=>{try{if(tauri)$("#ver").textContent=await tauri.app.getVersion()}catch{}coreState()})();
function i18n(){applyLayout();keyLabel();document.documentElement.lang=lang;$$("[data-t]").forEach(e=>e.textContent=t(e.dataset.t));$("#lang").textContent=lang=="ru"?"English":"Русский";
 config();saveHud();renderHw();if(last)render(last,false)}
$("#lang").onclick=()=>{lang=lang=="ru"?"en":"ru";set("lang",lang);i18n()};
$("#tcpu").value=get("tcpu",90);$("#tgpu").value=get("tgpu",85);
$("#tcpu").onchange=$("#tgpu").onchange=config;
const ACC={ochre:"#c99a4e",sage:"#8fa387",steel:"#7f98ad",terracotta:"#b9735a"};
invoke("install_prefs").then(raw=>{try{const pr=JSON.parse(raw||"{}");if(ACC[pr.accent])document.documentElement.style.setProperty("--accent",ACC[pr.accent]);
 if(!localStorage.getItem("lang")&&T[pr.lang]&&pr.lang!=lang){lang=pr.lang;i18n()}}catch{}});
i18n();
if(!get("seen",false))$("#modal").hidden=false;
if(tauri)tauri.event.listen("stats",e=>render(e.payload));
else{let k=0;const m=()=>{k++;render({cpu:42+Math.sin(k/4)*14+Math.random()*8,threads:16,cpu_temp:64,cpu_temp_src:"zone",gpu:68+Math.cos(k/6)*16+Math.random()*6,gpu_temp:78,gpu_name:"NVIDIA GeForce RTX 4070",ram_used:19.4*G,ram_total:32*G,
 disks:[{name:"C:\\",used:612*G,total:931*G},{name:"D:\\",used:1204*G,total:1863*G}],down:8.4*2**20,up:640*1024,ping:23,fps:144,fps_low:97,
 procs:[["chrome.exe",12.4,6.2],["Code.exe",6.1,2.3],["Discord.exe",2.8,.9],["Telegram.exe",1.2,.6],["dwm.exe",1,.3]].map(([name,cpu,r])=>({name,path:null,cpu,ram:r*G,protected:name=="dwm.exe"}))})};
 for(let j=0;j<110;j++)m();setInterval(m,1500)}
