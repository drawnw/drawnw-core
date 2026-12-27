/**
 * Types of a drawnw document, generated from the drawnw JSON Schema (drawnw/spec).
 * Do not edit: run `npm run gen:types` in bindings/ts.
 *
 * The schema cannot express every rule (see docs/spec.md of drawnw/spec); use `check` for those.
 */

/**
 * link の端点。次のいずれか 1 つの形で書く。
 *
 * This interface was referenced by `DrawnwDocument`'s JSON-Schema
 * via the `definition` "Endpoint".
 */
export type Endpoint =
  | {
      /**
       * 機器ID (devices を参照)
       */
      device: string;
      /**
       * インターフェースID (devices[].interfaces に宣言されていなくてもよい)
       */
      interface: string;
    }
  | {
      /**
       * クラウドID (clouds を参照)
       */
      cloud: string;
    }
  | {
      unknown: true;
    }
  | {
      none: true;
    };

/**
 * ネットワーク構成の事実を記録する DSL ファイル全体。
 */
export interface DrawnwDocument {
  areas?: Area[];
  circuits?: Circuit[];
  clouds?: Cloud[];
  devices?: Device[];
  /**
   * drawnw スキーマバージョン。同じ 0.3 の版 (0.3.0, 0.3.1, …) をすべて受け付ける (README の「版」)
   */
  drawnw: string;
  links?: Link[];
  network: NetworkMeta;
  segments?: Segment[];
}
/**
 * エリア (拠点・建物・フロア・ラックなど、機器の設置場所)。parent で入れ子にできる。
 *
 * This interface was referenced by `DrawnwDocument`'s JSON-Schema
 * via the `definition` "Area".
 */
export interface Area {
  /**
   * 補足
   */
  description?: string | null;
  /**
   * エリアID (ファイル内で一意)
   */
  id: string;
  /**
   * 所在地
   */
  location?: string | null;
  /**
   * エリア名
   */
  name?: string | null;
  /**
   * 親エリアID (areas を参照)。省略すると最上位のエリア
   */
  parent?: string | null;
}
/**
 * キャリア回線契約。結線 (link) とは分離して契約情報を保持する。
 *
 * This interface was referenced by `DrawnwDocument`'s JSON-Schema
 * via the `definition` "Circuit".
 */
export interface Circuit {
  /**
   * 契約帯域 (例: 100M, 1G)
   */
  bandwidth?: string | null;
  /**
   * 事業者発行の回線番号
   */
  circuit_id?: string | null;
  /**
   * 補足
   */
  description?: string | null;
  /**
   * 回線ID (ファイル内で一意)
   */
  id: string;
  /**
   * 回線事業者
   */
  provider: string;
  /**
   * サービス名 (例: IP-VPN, 広域イーサネット, インターネット接続)
   */
  service: string;
  /**
   * 契約の状態。active=契約中 / decommissioned=解約済み (履歴として保持)
   */
  status?: "active" | "decommissioned";
}
/**
 * クラウド (IP-VPN、インターネット等)。
 *
 * This interface was referenced by `DrawnwDocument`'s JSON-Schema
 * via the `definition` "Cloud".
 */
export interface Cloud {
  /**
   * 補足
   */
  description?: string | null;
  /**
   * クラウドID (ファイル内で一意)
   */
  id: string;
  /**
   * クラウドの種別
   */
  kind?: "vpn" | "internet" | "other";
  /**
   * クラウドの名称
   */
  name?: string | null;
}
/**
 * ネットワーク機器・端末。
 *
 * This interface was referenced by `DrawnwDocument`'s JSON-Schema
 * via the `definition` "Device".
 */
export interface Device {
  /**
   * 設置エリアID (areas を参照)
   */
  area: string;
  /**
   * 補足
   */
  description?: string | null;
  /**
   * 機器ID (ファイル内で一意)
   */
  id: string;
  /**
   * インターフェース定義
   */
  interfaces?: Interface[];
  /**
   * 機器名
   */
  name?: string | null;
  /**
   * 機種・型番
   */
  platform?: string | null;
  /**
   * 冗長構成を組む機器の組の名前 (同じ組の機器に同じ名前を指定)
   */
  redundancy_group?: string | null;
  /**
   * 機器の役割
   */
  role?:
    | "router"
    | "l3switch"
    | "l2switch"
    | "firewall"
    | "loadbalancer"
    | "wireless-controller"
    | "ap"
    | "server"
    | "client"
    | "other";
}
/**
 * 機器のインターフェース (物理・論理)。
 *
 * This interface was referenced by `DrawnwDocument`'s JSON-Schema
 * via the `definition` "Interface".
 */
export interface Interface {
  /**
   * 補足
   */
  description?: string | null;
  /**
   * インターフェースID (機器内で一意)
   */
  id: string;
  /**
   * IPv4アドレス
   */
  ipv4?: string | null;
  /**
   * IPv6アドレス (自動で付くリンクローカルアドレスは書かない)
   */
  ipv6?: string | null;
  /**
   * 所属する LAG (複数のポートを束ねたもの) の名前
   */
  lag?: string | null;
  /**
   * 機器の管理 (SSH / SNMP 等) に使うインターフェースであれば true
   */
  mgmt?: boolean | null;
  /**
   * インターフェース名
   */
  name?: string | null;
  /**
   * 所属セグメントIDの一覧 (segments を参照。複数の VLAN を流すトランクポートは複数書く)
   */
  segments?: string[];
}
/**
 * 機器間・機器-クラウド間の接続。type が接続の意味を決める。
 *
 * This interface was referenced by `DrawnwDocument`'s JSON-Schema
 * via the `definition` "Link".
 */
export interface Link {
  /**
   * 経由する回線契約ID (carrier では必須、他typeでは指定不可)
   */
  circuit?: string | null;
  /**
   * 補足
   */
  description?: string | null;
  /**
   * 両端点
   *
   * @minItems 2
   * @maxItems 2
   */
  endpoints: [Endpoint, Endpoint];
  /**
   * ケーブルに貼られたラベル (cable のみ。例: HQ-0123)
   */
  label?: string | null;
  /**
   * ケーブル・媒体種別 (cable のみ。例: UTP Cat6, SMF LR, DAC)
   */
  media?: string | null;
  /**
   * リンク速度 (cable のみ。例: 1G, 10G)
   */
  speed?: string | null;
  /**
   * 接続の種別。誰の線かで区別する。
   *   - cable    … 自分たちで敷いたケーブル (LAN ケーブル、光ファイバー、DAC 等)
   *   - wireless … 自分たちで設置した無線 (無線ブリッジ等)
   *   - carrier  … 事業者と契約した回線 (光回線、専用線、モバイル回線等。circuit が必須)
   */
  type: "cable" | "wireless" | "carrier";
}
/**
 * ネットワーク全体のメタ情報。
 *
 * This interface was referenced by `DrawnwDocument`'s JSON-Schema
 * via the `definition` "NetworkMeta".
 */
export interface NetworkMeta {
  /**
   * 補足
   */
  description?: string | null;
  /**
   * ネットワークID
   */
  id: string;
  /**
   * ネットワーク名
   */
  name?: string | null;
}
/**
 * セグメント (VLAN / サブネット)。
 *
 * This interface was referenced by `DrawnwDocument`'s JSON-Schema
 * via the `definition` "Segment".
 */
export interface Segment {
  /**
   * 所属エリアIDの一覧 (areas を参照。複数エリアに延伸している場合はすべてのエリアを書く。子孫のエリアにも及ぶ)
   *
   * @minItems 1
   */
  areas: [string, ...string[]];
  /**
   * 補足
   */
  description?: string | null;
  /**
   * セグメントID (ファイル内で一意)
   */
  id: string;
  /**
   * IPv4ネットワークアドレス (CIDR形式)
   */
  ipv4?: string | null;
  /**
   * IPv6ネットワークアドレス (CIDR形式)
   */
  ipv6?: string | null;
  /**
   * セグメント名
   */
  name?: string | null;
  /**
   * VLAN ID
   */
  vlan?: number | null;
}
