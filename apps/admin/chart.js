// One line over time with a crosshair, drawn as plain SVG.
const W=900,H=240,LEFT=44,RIGHT=16,TOP=14,BOTTOM=28;
const number=new Intl.NumberFormat('de-DE');
const short=new Intl.DateTimeFormat('de-DE',{day:'numeric',month:'short',timeZone:'UTC'});

// Round steps, so that the axis reads 0, 5, 10 and not 0, 3.7, 7.4.
function top(max) {
  const step=[1,2,2.5,5,10].map(f=>f*10**Math.floor(Math.log10(Math.max(max,4)/4))).find(s=>s*4>=max&&Number.isInteger(s));
  return (step??Math.ceil(max/4))*4;
}

export function lineChart(days,label) {
  const max=top(Math.max(...days.map(d=>d.value),0));
  const x=i=>LEFT+(days.length>1?i/(days.length-1):.5)*(W-LEFT-RIGHT);
  const y=v=>TOP+(1-v/max)*(H-TOP-BOTTOM);
  const grid=[0,1,2,3,4].map(i=>{const v=max/4*i;return `<line class="grid" x1="${LEFT}" x2="${W-RIGHT}" y1="${y(v)}" y2="${y(v)}"/><text class="tick" x="${LEFT-10}" y="${y(v)+4}" text-anchor="end">${number.format(v)}</text>`;}).join('');
  const every=Math.max(1,Math.ceil(days.length/6));
  const dates=days.map((d,i)=>(days.length-1-i)%every===0?`<text class="tick" x="${x(i)}" y="${H-6}" text-anchor="${i===days.length-1?'end':i===0?'start':'middle'}">${short.format(new Date(d.day))}</text>`:'').join('');
  const last=days.length-1;
  return `<div class="chart"><svg viewBox="0 0 ${W} ${H}" role="img" aria-label="${label}">${grid}${dates}<polyline class="line" points="${days.map((d,i)=>`${x(i)},${y(d.value)}`).join(' ')}"/><line class="cross" y1="${TOP}" y2="${H-BOTTOM}" hidden/><circle class="dot" r="4.5" cx="${x(last)}" cy="${y(days[last].value)}"/></svg><div class="tip" hidden></div></div>`;
}

export function hover(chart,days) {
  const svg=chart.querySelector('svg'),tip=chart.querySelector('.tip'),cross=chart.querySelector('.cross'),dot=chart.querySelector('.dot');
  const max=top(Math.max(...days.map(d=>d.value),0));
  const place=i=>{
    const cx=LEFT+(days.length>1?i/(days.length-1):.5)*(W-LEFT-RIGHT);
    dot.setAttribute('cx',cx);dot.setAttribute('cy',TOP+(1-days[i].value/max)*(H-TOP-BOTTOM));
    cross.setAttribute('x1',cx);cross.setAttribute('x2',cx);
    return cx;
  };
  svg.onpointermove=e=>{
    const box=svg.getBoundingClientRect();
    const at=((e.clientX-box.left)/box.width*W-LEFT)/(W-LEFT-RIGHT);
    const i=Math.min(days.length-1,Math.max(0,Math.round(at*(days.length-1))));
    const cx=place(i);
    cross.removeAttribute('hidden');tip.hidden=false;
    tip.textContent=`${short.format(new Date(days[i].day))}: ${number.format(days[i].value)}`;
    tip.style.left=`${Math.min(88,Math.max(12,cx/W*100))}%`;
  };
  svg.onpointerleave=()=>{place(days.length-1);cross.setAttribute('hidden','');tip.hidden=true;};
}
