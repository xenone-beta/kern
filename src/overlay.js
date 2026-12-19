const $=i=>document.getElementById(i);
function cfg(){let c={};try{c=JSON.parse(localStorage.getItem("hud"))||{}}catch{}return Object.assign({opacity:82,cpu:true,gpu:true,ram:true,ping:false},c)}
function r(k,v,t){const e=$(k);e.querySelector("i").style.transform=`scaleX(${(v||0)/100})`;const s=e.querySelectorAll("span");s[0].textContent=v==null?"--":Math.round(v)+"%";if(k!="ram")s[1].textContent=t==null?"":Math.round(t)+"°"}
const f=s=>{const c=cfg();document.body.style.setProperty("--o",c.opacity/100);for(const k of ["cpu","gpu","ram","ping"])$(k).hidden=!c[k];
r("cpu",s.cpu,s.cpu_temp);r("gpu",s.gpu,s.gpu_temp);r("ram",s.ram_used/s.ram_total*100);$("ping").querySelector("span").textContent=s.ping||"--";
$("fps").hidden=s.fps==null;if(s.fps!=null){const p=$("fps").querySelectorAll("span");p[0].textContent=Math.round(s.fps);p[1].textContent=Math.round(s.fps_low)}};
if(window.__TAURI__)__TAURI__.event.listen("stats",e=>f(e.payload));else f({cpu:42,cpu_temp:64,gpu:71,gpu_temp:78,ram_used:6,ram_total:10,ping:23,fps:144,fps_low:97});
