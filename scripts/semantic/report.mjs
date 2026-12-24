import { readFileSync } from "node:fs";
import { join } from "node:path";

// Keep the evidence self-contained so comparisons can be reviewed offline.
export function comparison(out, rows) {
  const images = rows.map(({ width, ms, ...stats }) => {
    const src = (suffix) =>
      "data:image/png;base64," +
      readFileSync(join(out, width + "-" + ms + suffix + ".png")).toString(
        "base64",
      );
    return {
      width,
      ms,
      ...stats,
      native: src("-native"),
      web: src(""),
      delta: src("-diff"),
      exact: src("-exact"),
    };
  });
  return `<!doctype html><html lang="pt-BR"><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Imhotep · Paridade visual</title>
<style>
body{font:16px/1.5 system-ui;color:#202820;background:#f6f5f2;margin:3vw auto;padding:0 4vw;max-width:1120px}h1{font: bold clamp(30px,4vw,52px) Georgia;margin:.3em 0}
header{font-weight:700;color:#a24630}select{font:inherit;background:white;padding:8px 15px;border-radius:10px;border:1px solid #cecac4;margin:4px 10px 4px 0}
section{display:flex;flex-wrap:wrap;gap:12px}strong{font-size:1.3em;display:block}section div{flex:1;min-width:150px;border-top:1px solid #ccc;padding-top:10px}
figure{position:relative;max-width:100%;margin:18px auto}img{width:100%;display:block}#front{position:absolute;inset:0}input{width:100%;accent-color:#a24630}label{display:inline-block}
</style><header>IMHOTEP &nbsp; / &nbsp; CONFERÊNCIA FISCAL</header>
<h1>Paridade visual</h1>
<label>Largura <select id="size"><option>1080</option><option>768</option><option>390</option></select></label>
<label>Tempo <select id="time"><option>0</option><option>240</option><option>480</option></select>ms</label>
<label>Vista <select id="view"><option value="split">Comparar</option><option value="native">Rust</option><option value="web">React</option><option value="delta">Diferenças acima de 32</option><option value="exact">Qualquer diferença RGB</option></select></label>
<p id="note"></p><section id="stats"></section>
<figure><input aria-label="Divisão da imagem" id="slider" type="range" value="50"><div style="position:relative"><img id="back" alt="Captura ou mapa de diferenças"><img id="front" alt="Render nativo"></div></figure>
<script>
const data=${JSON.stringify(images)},el=id=>document.getElementById(id);
function show(){
 const r=data.find(r=>r.width==el("size").value&&r.ms==el("time").value),v=el("view").value,split=v==="split";
 el("stats").innerHTML=[["Camadas alinhadas",(r.boxes-r.geometryMismatches)+" / "+r.boxes],["Diferença acima de 32",r.changedPercent+"%"],["Pixels RGB idênticos",r.exactMatchPercent+"%"],["Pixels distintos",r.exactDifferences],["SSIM · Desigma",r.ssim.toFixed(6)],["Suavização estimada",r.antialiasPixels]].map(([label,n])=>"<div>"+label+"<strong>"+n+"</strong></div>").join("");
 el("note").textContent=split?"Arraste para comparar Rust à esquerda e React à direita.":v==="delta"||v==="exact"?"Vermelho indica os pixels divergentes pelo critério escolhido.":"Render independente de "+r.width+" × "+r.height+" px.";
 el("back").src=split?r.web:r[v];el("front").src=r.native;el("slider").hidden=!split;el("front").style.display=split?"block":"none";document.querySelector("figure").style.width=r.width+"px";
 el("front").style.clipPath="inset(0 "+(100-el("slider").value)+"% 0 0)";
}
document.onchange=show;el("slider").oninput=()=>el("front").style.clipPath="inset(0 "+(100-el("slider").value)+"% 0 0)";show()
</script></html>`;
}
