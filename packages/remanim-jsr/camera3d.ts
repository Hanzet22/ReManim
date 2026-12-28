//! Bindings kamera 3D (port math dari Camera3D::project) + counter mobject 3D.
//! (Dipecah dari mod.ts — verbatim.)

import type { Point3 } from "./mod.ts";

const finite = (values: readonly number[], label = "values"): void => {
  if (!values.every(Number.isFinite)) throw new TypeError(`${label} must contain only finite numbers`);
};

export interface Camera3DOptions {
  theta: number;      // azimuth (rad), 0 = kamera dari depan (+z)
  phi: number;        // elevasi (rad), 0 = sejajar layar, PI/2 = dari atas
  distance: number;
  focalDistance: number;
  zoom: number;
  perspective: boolean;
}
const EPS = 1e-3;
/** Proyeksikan titik 3D -> [sx, sy, depth] (unit scene, painter's depth). */
export function cameraProject(cam: Camera3DOptions, x:number, y:number, z:number): Point3 {
  finite([cam.theta,cam.phi,cam.distance,cam.focalDistance,cam.zoom,x,y,z], "camera and point");
  const phi=Math.max(-1.5533, Math.min(1.5533, cam.phi));
  const st=Math.sin(cam.theta), ct=Math.cos(cam.theta);
  const sp=Math.sin(phi), cp=Math.cos(phi);
  const eye=[st*cp*cam.distance, sp*cam.distance, ct*cp*cam.distance];
  const fl=Math.hypot(eye[0],eye[1],eye[2]);
  const fwd=[-eye[0]/fl,-eye[1]/fl,-eye[2]/fl]; // eye -> origin (focal point)
  // right = fwd x worldUp(0,1,0); up = right x fwd
  const right=[-fwd[2],0,fwd[0]];
  const rl=Math.hypot(right[0],right[1],right[2])||1;
  right[0]/=rl; right[2]/=rl;
  const up=[
    right[1]*fwd[2]-right[2]*fwd[1],
    right[2]*fwd[0]-right[0]*fwd[2],
    right[0]*fwd[1]-right[1]*fwd[0],
  ];
  const d=[x,y,z]; // focal point = origin
  const xc=d[0]*right[0]+d[1]*right[1]+d[2]*right[2];
  const yc=d[0]*up[0]+d[1]*up[1]+d[2]*up[2];
  const depth=d[0]*fwd[0]+d[1]*fwd[1]+d[2]*fwd[2];
  if (cam.perspective) {
    const denom=Math.max(cam.focalDistance+depth, EPS*cam.focalDistance);
    const s=cam.focalDistance/denom;
    return [xc*cam.zoom*s, yc*cam.zoom*s, depth+0];
  }
  return [xc*cam.zoom, yc*cam.zoom, depth+0];
}
/** Depth satu titik (positif = masuk layar) untuk sorting painter. */
export function cameraDepth(cam: Pick<Camera3DOptions,"theta"|"phi"|"distance">, x:number, y:number, z:number):number {
  finite([cam.theta,cam.phi,cam.distance,x,y,z], "camera and point");
  const p=cameraProject({...cam, focalDistance:50, zoom:1, perspective:true}, x, y, z);
  return p[2];
}

// ---------------------------------------------------------------------------
// Konstanta 3D mobjects (padanan builder Rust)
// ---------------------------------------------------------------------------

export function surfaceQuadCount(resU:number, resV:number):number {
  finite([resU,resV], "resolution");
  return Math.max(1,Math.trunc(resU))*Math.max(1,Math.trunc(resV));
}
export function sphereQuadCount(resTheta:number, resPhi:number):number {
  finite([resTheta,resPhi], "resolution");
  return Math.max(2,Math.trunc(resTheta))*Math.max(3,Math.trunc(resPhi));
}
export function torusQuadCount(resU:number, resV:number):number {
  finite([resU,resV], "resolution");
  return Math.max(3,Math.trunc(resU))*Math.max(3,Math.trunc(resV));
}
export function cubeFaceCount():number { return 6; }
/** Titik permukaan bola (theta polar dari +y, phi azimuth). */
export function spherePoint(center:Point3, radius:number, theta:number, phi:number):Point3 {
  finite([...center,radius,theta,phi], "sphere params");
  return [
    center[0]+radius*Math.sin(theta)*Math.cos(phi),
    center[1]+radius*Math.cos(theta),
    center[2]+radius*Math.sin(theta)*Math.sin(phi),
  ];
}
/** Titik permukaan torus (u/v sudut, R ring, r tabung). */
export function torusPoint(center:Point3, bigR:number, smallR:number, u:number, v:number):Point3 {
  finite([...center,bigR,smallR,u,v], "torus params");
  return [
    center[0]+(bigR+smallR*Math.cos(v))*Math.cos(u),
    center[1]+smallR*Math.sin(v),
    center[2]+(bigR+smallR*Math.cos(v))*Math.sin(u),
  ];
}
