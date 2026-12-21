/** ReManim native Node.js API. Linux x64 GNU/glibc binary in v1.0.0. */
export type Point3 = readonly [number, number, number];
export interface CubicBezier { p0: Point3; p1: Point3; p2: Point3; p3: Point3; }
export declare function version(): string;
export declare function lineLength(x1:number,y1:number,z1:number,x2:number,y2:number,z2:number):number;
export declare function circleCurveCount(radius:number):number;
export declare function cubicBezierPoint(p0x:number,p0y:number,p0z:number,p1x:number,p1y:number,p1z:number,p2x:number,p2y:number,p2z:number,p3x:number,p3y:number,p3z:number,t:number):Point3;
export declare function cubicBezierTangent(p0x:number,p0y:number,p0z:number,p1x:number,p1y:number,p1z:number,p2x:number,p2y:number,p2z:number,p3x:number,p3y:number,p3z:number,t:number):Point3;
export declare function linear(t:number):number;
export declare function smooth(t:number):number;
export declare function easeInOut(t:number):number;
export declare function easeOutCubic(t:number):number;
export declare function thereAndBack(t:number):number;
export declare function rushInto(t:number):number;
export declare function rushFrom(t:number):number;
export declare function wiggle(t:number,wiggles:number):number;
