// A button that answers only a long press, with a pointer or with the Enter key. It fills from
// left to right meanwhile. Letting go early sends nothing.
//   find   the button on the page now, if there is one: `data-hold` is the time in milliseconds
//          and `data-early` the words for a press that was too short
//   done   receives the form of the button after a full press
//   early  shows the words
// Returns a function that tells whether a press is under way.
export function holdButton(find,done,early){
  let press=null;
  function end(){
    if(!press)return;
    clearTimeout(press.timer);
    press.fill.cancel();
    press.button.classList.remove("held");
    press=null;
  }
  function start(button,by){
    if(press||button.disabled)return;
    const form=button.form;
    // Blanks alone are no message. The browser points at the empty field.
    for(const field of form.elements)if(field.required)field.value=field.value.trim();
    if(!form.reportValidity())return;
    const time=Number(button.dataset.hold);
    const fill=button.querySelector("i").animate([{transform:"scaleX(0)"},{transform:"scaleX(1)"}],{duration:time,fill:"forwards"});
    button.classList.add("held");
    press={button,by,fill,timer:setTimeout(()=>{
      end();
      // Another screen may have replaced the button.
      if(button.isConnected)done(form);
    },time)};
  }
  function release(by){
    if(press?.by!==by)return;
    const words=press.button.dataset.early;
    end();
    early(words);
  }
  const target=e=>e.target.closest?.("button[data-hold]");
  document.addEventListener("pointerdown",e=>{
    const button=target(e);
    if(!button||e.button!==0)return;
    // A finger that slides a little still holds the button.
    button.setPointerCapture(e.pointerId);
    start(button,e.pointerId);
  });
  window.addEventListener("pointerup",e=>release(e.pointerId));
  window.addEventListener("pointercancel",e=>release(e.pointerId));
  document.addEventListener("contextmenu",e=>{if(target(e))e.preventDefault()});
  // Before the shortcuts of the game. Enter in the text field holds the button too.
  document.addEventListener("keydown",e=>{
    if(e.key==="Escape")return end();
    const button=find();
    if(!button||e.isComposing||e.key!=="Enter"&&!(e.key===" "&&target(e)))return;
    const other=e.target.closest?.("button,a");
    if(other&&other!==button)return;
    e.preventDefault();
    e.stopPropagation();
    if(!e.repeat)start(button,"key");
  },true);
  document.addEventListener("keyup",e=>{if(e.key==="Enter"||e.key===" ")release("key")},true);
  window.addEventListener("blur",end);
  return ()=>!!press;
}
