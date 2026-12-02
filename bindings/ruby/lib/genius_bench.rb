# frozen_string_literal: true

require_relative "genius_bench/version"

versioned = File.join(__dir__, "genius_bench", RUBY_VERSION[/\d+\.\d+/], "semantic_ruby")
require_relative File.exist?("#{versioned}.#{RbConfig::CONFIG["DLEXT"]}") ? versioned : "genius_bench/semantic_ruby"

module GeniusBench
  class Task
    CheckOutcome = Data.define(:changed_files, :verification, :response, :facts)
    private_constant :CheckOutcome

    def grade(outcome:)
      assess(outcome: outcome).scores
    end

    def grade_reference(verification:)
      grade(outcome: reference_outcome(verification))
    end

    private

    def evaluate(outcome)
      facts = outcome.facts.map { |name, value| [name, plain(value)] }
      @criterion.call(CheckOutcome.new(outcome.changed_files, outcome.verification, plain(outcome.response), facts))
    end

    def plain(value)
      case value
      when Value::Null then nil
      when Value::List then value.items.map { |item| plain(item) }
      when Value::Record
        value.fields.each_with_object({}) { |(name, item), fields| fields[name] = plain(item) unless fields.key?(name) }
      else value.value
      end
    end
  end

  def self.from_struct(value:)
    raise TypeError, "Expected a Struct or Data instance" unless value.is_a?(Struct) || value.is_a?(Data)

    Value.from_ruby(value: project_struct(value, active: {}.compare_by_identity, depth: 1))
  end

  def self.project_struct(item, active:, depth:)
    structured = item.is_a?(Struct) || item.is_a?(Data)
    return item unless structured || item.is_a?(Array) || item.is_a?(Hash)
    raise ArgumentError, "Cyclic struct value" if active.key?(item)
    raise ArgumentError, "Struct value nesting exceeds #{NESTING_LIMIT} levels" if depth > NESTING_LIMIT

    active[item] = true
    begin
      if structured
        item.members.to_h { |member| [member.to_s, project_struct(item.public_send(member), active: active, depth: depth + 1)] }
      elsif item.is_a?(Hash)
        item.to_h { |name, child| [name, project_struct(child, active: active, depth: depth + 1)] }
      else
        item.map { |child| project_struct(child, active: active, depth: depth + 1) }
      end
    ensure
      active.delete(item)
    end
  end

  private_class_method :project_struct
end
