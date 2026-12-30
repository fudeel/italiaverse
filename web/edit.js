// The world editor of the administration. A number typed there is a change of what is there:
// 500 adds 500, -500 takes 500 away and an empty field leaves the value alone.
export const after=(now,by,min,max)=>Math.min(max,Math.max(min,now+Math.trunc(by)));

// The order for the host: the touched fields on top of `value`, which is everything the region
// or the province holds at that moment. The names of the orders are those of `src/steward.rs`.
export function order(province,at,value,fields,research=[]) {
  for(const f of fields) {
    const [key,i]=f.name.split("."),old=i===undefined?value[key]:value[key][i];
    const v=key==="research"?research:key==="plots"?(f.value?{kind:f.value.split(":")[0],level:+f.value.split(":")[1]}:null):
      f.type==="checkbox"?f.checked:f.type==="number"?after(old,+f.value,+f.dataset.min,+f.dataset.max):+f.value;
    if(i===undefined)value[key]=v;
    else value[key][i]=v;
  }
  return {[province?"Province":"Region"]:[at,value]};
}
