// Vangt een fout in één scherm op, zodat de rest van het dashboard tijdens een uitzending blijft
// werken. Live verandert er niet door: dat beeld maken de Renderers.
import { Component } from "react";
import type { ReactNode } from "react";

export class Vangnet extends Component<{ children: ReactNode }, { fout: string | null }> {
  state = { fout: null as string | null };

  static getDerivedStateFromError(e: unknown) {
    return { fout: e instanceof Error ? e.message : String(e) };
  }

  render() {
    if (this.state.fout === null) return this.props.children;
    return (
      <div className="vangnet" role="alert">
        <h2>Dit scherm is vastgelopen</h2>
        <p>Het beeld op tv blijft gewoon staan. De andere schermen werken nog.</p>
        <button type="button" className="knop" onClick={() => this.setState({ fout: null })}>
          Probeer opnieuw
        </button>
        <small className="mono">{this.state.fout}</small>
      </div>
    );
  }
}
