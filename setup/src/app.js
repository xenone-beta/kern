const T={ru:{setup:"Установка",tag:"Монитор ПК для Windows: нагрузка, температуры, FPS и причины тормозов.",accent:"Акцентный цвет",custom:"Выборочная",quick:"Быстрая установка",
 customd:"Выбери папку и что создать.",browse:"Обзор",desktop:"Ярлык на рабочем столе",menu:"Ярлык в меню Пуск",auto:"Запускать вместе с Windows",autod:"Kern сам свернётся в трей",back:"Назад",install:"Установить",
 installing:"Установка",steps:["Закрываю Kern","Копирую файлы","Ярлыки и параметры","Завершаю"],done:"Готово",donep:"Kern установлен. Открой его из меню Пуск или с рабочего стола.",run:"Запустить Kern",finish:"Закрыть",
 installed:"Kern уже установлен",instdesc:"Версия {v}. Можно переустановить поверх с теми же настройками или удалить.",where:"Папка",repair:"Восстановить",remove:"Удалить",sure:"Точно удалить?",
 removed:"Kern удалён",removedp:"Файлы, ярлыки и автозапуск убраны. Настройки в профиле остались.",errdir:"Нужен полный путь, например C:\\Programs",errgen:"Не получилось. Закрой Kern и попробуй ещё раз",c:["Охра","Шалфей","Сталь","Терракота"]},
en:{setup:"Setup",tag:"PC monitor for Windows: load, temperatures, FPS and the reasons for lag.",accent:"Accent color",custom:"Custom",quick:"Quick install",
 customd:"Pick a folder and what to create.",browse:"Browse",desktop:"Desktop shortcut",menu:"Start menu shortcut",auto:"Start with Windows",autod:"Kern minimizes to the tray",back:"Back",install:"Install",
 installing:"Installing",steps:["Closing Kern","Copying files","Shortcuts and settings","Finishing"],done:"All done",donep:"Kern is installed. Open it from the Start menu or the desktop.",run:"Launch Kern",finish:"Close",
 installed:"Kern is already installed",instdesc:"Version {v}. Reinstall on top with the same settings, or remove it.",where:"Folder",repair:"Repair",remove:"Uninstall",sure:"Really uninstall?",
 removed:"Kern removed",removedp:"Files, shortcuts and autostart are gone. Your settings in the profile stay.",errdir:"Enter a full path, e.g. C:\\Programs",errgen:"That failed. Close Kern and try again",c:["Ochre","Sage","Steel","Terracotta"]}};
const ACC={ochre:"#c99a4e",sage:"#8fa387",steel:"#7f98ad",terracotta:"#b9735a"};
const $=s=>document.querySelector(s),$$=s=>[...document.querySelectorAll(s)],tauri=window.__TAURI__;
const invoke=(c,a)=>tauri?tauri.core.invoke(c,a):mock(c,a);
let st=null,o={dir:"",desktop:true,menu:true,autostart:false,lang:"ru",accent:"ochre"},page="",armed=false,armT;
const t=k=>T[o.lang][k];
function show(p){page=p;$$(".page").forEach(e=>e.hidden=e.id!="p-"+p);$("#lang").hidden=!["welcome","options"].includes(p)}
function paint(){document.documentElement.lang=o.lang;document.documentElement.style.setProperty("--accent",ACC[o.accent]);
 $$("[data-t]").forEach(e=>e.textContent=t(e.dataset.t));$("#lang").textContent=o.lang=="ru"?"English":"Русский";
 $("#sw").replaceChildren(...Object.keys(ACC).map((k,i)=>{const d=document.createElement("i");d.style.background=ACC[k];d.title=t("c")[i];d.className=k==o.accent?"on":"";d.onclick=()=>{o.accent=k;paint()};return d}));
 $("#steps").replaceChildren(...t("steps").map(s=>{const d=document.createElement("div");d.textContent=s;return d}));
 $("#ver").textContent="v"+(st?.version||"");$("#dir").value=o.dir;
 for(const [id,k] of [["desktop","desktop"],["menu","menu"],["auto","autostart"]])$("#t-"+id).classList.toggle("on",o[k]);
 if(st?.installed){$("#mdesc").textContent=t("instdesc").replace("{v}",st.installed.version);$("#mdir").textContent=st.installed.dir}
 $("#remove").textContent=t(armed?"sure":"remove")}
$("#lang").onclick=()=>{o.lang=o.lang=="ru"?"en":"ru";paint()};
for(const [id,k] of [["desktop","desktop"],["menu","menu"],["auto","autostart"]])$("#t-"+id).onclick=()=>{o[k]=!o[k];paint()};
$("#t-run").onclick=e=>e.currentTarget.classList.toggle("on");
$("#dir").oninput=e=>o.dir=e.target.value;
$("#browse").onclick=async()=>{const d=await invoke("browse",{start:o.dir});if(d){o.dir=d;paint()}};
$("#custom").onclick=()=>show("options");$("#back").onclick=()=>show("welcome");
$$("[data-win]").forEach(b=>b.onclick=()=>invoke("window_action",{action:b.dataset.win}));
let shown=0,target=0,raf;
function tick(){shown+=(target-shown)*.14;if(Math.abs(target-shown)<.2)shown=target;$("#num").textContent=Math.round(shown);if(shown!=target)raf=requestAnimationFrame(tick)}
function progress({pct,step}){target=pct;$("#bar").style.transform=`scaleX(${pct/100})`;cancelAnimationFrame(raf);tick();
 [...$("#steps").children].forEach((d,i)=>d.className=i<step?"ok":i==step?"act":"")}
if(tauri)tauri.event.listen("progress",e=>progress(e.payload));
async function run(){show("progress");shown=target=0;progress({pct:0,step:0});
 try{await invoke("install",{opts:o});await new Promise(r=>setTimeout(r,600));
  $("#donet").textContent=t("done");$("#donep").textContent=t("donep");$("#t-run").hidden=false;show("done")}
 catch(e){show(st?.installed?"manage":"options");const msg=String(e)=="dir"?t("errdir"):t("errgen");$("#oerr").textContent=msg;$("#merr").textContent=msg}}
$("#quick").onclick=run;$("#go").onclick=()=>{$("#oerr").textContent="";run()};$("#repair").onclick=()=>{o.dir=st.installed.dir;run()};
$("#remove").onclick=async()=>{clearTimeout(armT);if(!armed){armed=true;paint();armT=setTimeout(()=>{armed=false;paint()},3000);return}
 armed=false;try{await invoke("uninstall",{dir:st.installed.dir});$("#donet").textContent=t("removed");$("#donep").textContent=t("removedp");$("#t-run").hidden=true;$("#run-l")&&0;show("done");removed=true}
 catch{$("#merr").textContent=t("errgen");paint()}};
let removed=false;
$("#finish").onclick=async()=>{if(!removed&&$("#t-run").classList.contains("on"))await invoke("launch",{dir:o.dir});invoke("window_action",{action:"close"})};
(async()=>{st=await invoke("state");o={...o,...st.opts};if(!st.installed)o.dir=st.opts.dir;paint();
 const un=await invoke("wants_uninstall");show(st.installed?"manage":"welcome");if(un&&st.installed)$("#remove").click()})();
async function mock(c,a){await new Promise(r=>setTimeout(r,60));
 if(c=="state")return{version:"0.2.7",installed:null,opts:{dir:"C:\\Users\\you\\AppData\\Local\\Programs\\Kern",desktop:true,menu:true,autostart:false,lang:"ru",accent:"ochre"}};
 if(c=="wants_uninstall")return false;
 if(c=="install"){window.__calls=[...(window.__calls||[]),a];for(let i=0;i<=20;i++){progress({pct:i*5,step:Math.min(3,Math.floor(i/6))});await new Promise(r=>setTimeout(r,70))}}
 if(c=="browse")return"D:\\Apps";return null}
