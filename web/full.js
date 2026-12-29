// Full screen for the game. A page may only ask for it in answer to a press, and every new page
// starts without it. So the first tap or click brings it, also on the loading screen, unless the
// player has turned it off with the button.
//   button  turns it on and off, and the browser remembers what the player chose
//   hint    a line of the loading screen that says what to do
//   say     shows a message for a number of milliseconds
import {t} from "./text.js";
const CHOICE="risorgimento-full";

export function fullScreen(button,hint,say) {
  const root=document.documentElement;
  const enter=root.requestFullscreen||root.webkitRequestFullscreen;
  const leave=document.exitFullscreen||document.webkitExitFullscreen;
  const able=!!enter&&!!(document.fullscreenEnabled||document.webkitFullscreenEnabled);
  const full=()=>!!(document.fullscreenElement||document.webkitFullscreenElement);
  // Opened from an icon on the home screen, or after F11, the game has no bars to hide.
  const bare=matchMedia("(display-mode: fullscreen), (display-mode: standalone)");
  // Only browsers on an iPhone or iPad have this. The iPhone gives full screen to films alone,
  // so there the way is an icon on the home screen.
  const apple="standalone" in navigator&&navigator.maxTouchPoints>0,iphone=apple&&!able;
  let off=false;
  try{off=localStorage.getItem(CHOICE)==="off"}catch{}
  let waiting=able&&!off&&!bare.matches;

  function show() {
    const on=full();
    if(on)waiting=false;
    button.hidden=!on&&(bare.matches||!able&&!iphone);
    button.setAttribute("aria-pressed",on);
    button.title=on?t("play.full_screen_leave"):t("play.full_screen");
    button.setAttribute("aria-label",button.title);
    hint.hidden=!waiting&&!iphone||bare.matches;
    hint.lastElementChild.textContent=iphone?t("play.full_screen_iphone"):matchMedia("(pointer:coarse)").matches?t("play.full_screen_tap"):t("play.full_screen_click");
    // Safari on the iPad lays a button of its own over the top left corner. See --top in hud.css.
    root.classList.toggle("apple-full",on&&apple);
    // Escape closes the screens of the game. Where the browser allows it, only holding the key
    // leaves full screen.
    if(on)navigator.keyboard?.lock?.(["Escape"]).catch(()=>{});
  }
  const start=()=>{
    // Safari before 16.4 returns nothing. A refused request leaves the next press to try again.
    enter.call(root,{navigationUI:"hide"})?.catch(()=>{});
  };
  // A finger that moved the map gives no click. A link opens another page, which ends full screen.
  const first=e=>{
    if(waiting&&!full()&&!e.button&&!button.contains(e.target)&&!e.target.closest?.("a[href]"))start();
  };
  for(const name of ["pointerup","click"])document.addEventListener(name,first,true);
  button.addEventListener("click",()=>{
    if(!able)return say(t("play.full_screen_iphone"),9000);
    waiting=false;
    const on=!full();
    if(on)start();
    else leave.call(document);
    try{localStorage.setItem(CHOICE,on?"on":"off")}catch{}
  });
  for(const name of ["fullscreenchange","webkitfullscreenchange"])document.addEventListener(name,show);
  bare.addEventListener("change",show);
  show();
}
