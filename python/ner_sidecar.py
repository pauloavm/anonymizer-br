"""Detecta nomes de pessoas em texto livre. Usado pelo app, 100% offline.

Uso:
  python ner_sidecar.py --check        -> diz se as bibliotecas estão disponíveis
  echo '{"text": "..."}' | python ner_sidecar.py
                                       -> {"entities": [{"text": "...", "label": "PERSON"}]}

Tenta Presidio (com spaCy em português); se não houver, usa só o spaCy.
Nenhuma chamada de rede é feita.
"""
import json
import sys

MODELS = ["pt_core_news_lg", "pt_core_news_md", "pt_core_news_sm"]


def load_spacy():
    import spacy

    for m in MODELS:
        try:
            return spacy.load(m), m
        except OSError:
            continue
    raise RuntimeError("nenhum modelo spaCy em português instalado (pt_core_news_*)")


def main():
    if "--check" in sys.argv:
        try:
            _, model = load_spacy()
        except Exception as e:  # noqa: BLE001
            print(f"indisponível: {e}")
            sys.exit(1)
        try:
            import presidio_analyzer  # noqa: F401

            print(f"ok: spaCy ({model}) + Presidio")
        except ImportError:
            print(f"ok: spaCy ({model})")
        return

    try:
        data = json.loads(sys.stdin.read() or "{}")
        text = data.get("text", "")
        nlp, _ = load_spacy()
        # textos grandes são processados em blocos para não estourar a memória
        step = 200_000
        found = []
        for i in range(0, len(text), step):
            doc = nlp(text[i : i + step])
            for ent in doc.ents:
                if ent.label_ in ("PER", "PERSON"):
                    found.append({"text": ent.text, "label": "PERSON"})
        json.dump({"entities": found}, sys.stdout, ensure_ascii=False)
    except Exception as e:  # noqa: BLE001
        json.dump({"error": str(e)}, sys.stdout, ensure_ascii=False)
        sys.exit(1)


if __name__ == "__main__":
    main()
