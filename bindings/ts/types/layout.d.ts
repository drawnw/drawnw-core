/**
 * Types of a drawnw-layout file (a view), generated from the drawnw-layout JSON Schema (drawnw/spec).
 * Do not edit: run `npm run gen:types` in bindings/ts.
 *
 * Matching a view with its drawnw file is not expressed here; use `checkLayout` for it.
 */

/**
 * 1 つの要素の行と列。要素は area / device / cloud / segment / unknown / none のどれか 1 つで指す
 *
 * This interface was referenced by `DrawnwLayoutDocument`'s JSON-Schema
 * via the `definition` "Cell".
 */
export type Cell = {
  /**
   * エリアの ID
   */
  area?: string;
  /**
   * クラウドの ID
   */
  cloud?: string;
  /**
   * 列の番号。0 が一番左
   */
  column: number;
  /**
   * 機器の ID
   */
  device?: string;
  none?: OtherEnd;
  /**
   * 行の番号。0 が一番上
   */
  row: number;
  /**
   * セグメントの ID (bus のバス)
   */
  segment?: string;
  unknown?: OtherEnd1;
} & Cell1;
export type Cell1 = {
  [k: string]: unknown;
};

/**
 * drawnw ファイル (事実) から図を描くための、見せ方のファイル全体。1 ファイルが 1 つの図を表す。
 */
export interface DrawnwLayoutDocument {
  /**
   * drawnw-layout スキーマバージョン
   */
  drawnwLayout: string;
  /**
   * 図の種類 (描き方)
   */
  kind: "diagram" | "bus";
  /**
   * 要素ごとの、枠の中での行と列。書かなかった要素の置き場所は spec.md の規則で決まる
   */
  layout?: Cell[];
  show?: Show;
  /**
   * 図の元になる drawnw ファイル。このファイルから見た相対パス (ファイル名だけなら同じフォルダ)
   */
  source: string;
  /**
   * 図の名前
   */
  title: string;
}
/**
 * 接続先なしの端点。その link のもう一方の端点 (機器の IF) で指す
 */
export interface OtherEnd {
  device: string;
  interface: string;
}
/**
 * 接続先不明の端点。その link のもう一方の端点 (機器の IF) で指す
 */
export interface OtherEnd1 {
  device: string;
  interface: string;
}
/**
 * 図に何を描くか。省略した項目は既定 (spec.md) に従う
 *
 * This interface was referenced by `DrawnwLayoutDocument`'s JSON-Schema
 * via the `definition` "Show".
 */
export interface Show {
  exclude?: Filter;
  include?: Filter1;
  /**
   * 描く link の type。省略するとすべて。bus では使わない
   */
  links?: ("cable" | "wireless" | "carrier")[];
  /**
   * セグメントの ID。diagram では色の領域を描くセグメント、bus ではバスとして描くセグメント。省略するとどれも描かない
   */
  segments?: string[];
}
/**
 * これに当てはまる要素を描かない。include の後に適用する
 */
export interface Filter {
  /**
   * エリアの ID。そのエリアの子孫のエリアと、それらのエリアの機器も対象になる
   */
  areas?: string[];
  /**
   * クラウドの ID
   */
  clouds?: string[];
  /**
   * 機器の ID
   */
  devices?: string[];
  /**
   * 機器の役割
   */
  roles?: (
    | "router"
    | "l3switch"
    | "l2switch"
    | "firewall"
    | "loadbalancer"
    | "wireless-controller"
    | "ap"
    | "server"
    | "client"
    | "other"
  )[];
}
/**
 * これに当てはまる要素だけを描く。省略するとすべて
 */
export interface Filter1 {
  /**
   * エリアの ID。そのエリアの子孫のエリアと、それらのエリアの機器も対象になる
   */
  areas?: string[];
  /**
   * クラウドの ID
   */
  clouds?: string[];
  /**
   * 機器の ID
   */
  devices?: string[];
  /**
   * 機器の役割
   */
  roles?: (
    | "router"
    | "l3switch"
    | "l2switch"
    | "firewall"
    | "loadbalancer"
    | "wireless-controller"
    | "ap"
    | "server"
    | "client"
    | "other"
  )[];
}
/**
 * 要素の絞り込み。いずれかの条件に当てはまる要素が対象になる
 *
 * This interface was referenced by `DrawnwLayoutDocument`'s JSON-Schema
 * via the `definition` "Filter".
 */
export interface Filter2 {
  /**
   * エリアの ID。そのエリアの子孫のエリアと、それらのエリアの機器も対象になる
   */
  areas?: string[];
  /**
   * クラウドの ID
   */
  clouds?: string[];
  /**
   * 機器の ID
   */
  devices?: string[];
  /**
   * 機器の役割
   */
  roles?: (
    | "router"
    | "l3switch"
    | "l2switch"
    | "firewall"
    | "loadbalancer"
    | "wireless-controller"
    | "ap"
    | "server"
    | "client"
    | "other"
  )[];
}
/**
 * link のもう一方の端点。drawnw の端点 { device, interface } と同じ形
 *
 * This interface was referenced by `DrawnwLayoutDocument`'s JSON-Schema
 * via the `definition` "OtherEnd".
 */
export interface OtherEnd2 {
  device: string;
  interface: string;
}
