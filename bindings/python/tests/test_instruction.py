import pytest

import genius_bench as k
from contracts import ValueObjectContract


class TestInstructionIsAValueObject(ValueObjectContract):
    attribute = "prompt"

    def build(self):
        return k.Instruction(prompt="change")


class TestNew:
    def test_exposes_the_prompt(self):
        assert k.Instruction(prompt="observe").prompt == "observe"

    def test_requires_the_prompt_keyword(self):
        with pytest.raises(TypeError):
            k.Instruction("prompt")


class TestToPython:
    def test_returns_the_prompt(self):
        assert k.Instruction(prompt="observe").to_python() == {"prompt": "observe"}
